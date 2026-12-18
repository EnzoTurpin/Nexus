//! Agent : mène un tour de conversation, du message de l'utilisateur à la réponse enregistrée.

use std::sync::{Arc, Mutex};

use anthropic::types::beta::messages::BetaMessageParam;
use jiff::Timestamp;
use nexus_core::{Clock, MicroUsd};
use nexus_storage::{ConversationId, ProfileStore, RequestContext};
use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use crate::budget::check_budget;
use crate::client::{ModelClient, StreamOutcome};
use crate::configuration::current_configuration;
use crate::date_message::date_message;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::history::encode;
use crate::request::build_request;
use crate::store::SharedStore;

mod outcome;
mod repair;
#[cfg(test)]
mod test_helpers;

/// Agent conversationnel d'un profil déverrouillé.
pub struct Agent {
    client: ModelClient,
    store: SharedStore,
    clock: Arc<dyn Clock>,
}

impl Agent {
    /// Agent qui parle à l'API avec `api_key` et enregistre tout dans `store`.
    ///
    /// # Errors
    ///
    /// [`AgentError::InvalidApiKey`] si le client de l'API refuse la clé.
    pub fn new(
        api_key: &SecretString,
        store: Arc<Mutex<ProfileStore>>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, AgentError> {
        Ok(Self::with_client(ModelClient::new(api_key)?, store, clock))
    }

    pub(crate) fn with_client(
        client: ModelClient,
        store: Arc<Mutex<ProfileStore>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            client,
            store: SharedStore::new(store),
            clock,
        }
    }

    /// Archive la conversation ouverte, s'il y en a une, et en ouvre une nouvelle.
    ///
    /// # Errors
    ///
    /// [`AgentError::Storage`] ou [`AgentError::StoreUnavailable`] si le stockage échoue.
    pub async fn start_new_conversation(&mut self) -> Result<ConversationId, AgentError> {
        let now = self.clock.now();
        let configuration = current_configuration();
        self.store
            .run(move |store| {
                if let Some(open) = store.current_conversation()? {
                    store.archive_conversation(open, now)?;
                }
                store.open_conversation(&configuration, now)
            })
            .await
    }

    /// Envoie `text` à Claude et relaie sa réponse dans `events`.
    ///
    /// Les tours se suivent : `&mut self` empêche d'en lancer deux à la fois.
    ///
    /// # Errors
    ///
    /// Une erreur métier ([`AgentError::EmptyMessage`], [`AgentError::BudgetExhausted`], erreurs
    /// de l'API) ou système (réseau, stockage, réponse illisible).
    pub async fn send(
        &mut self,
        text: &str,
        monthly_budget: Option<MicroUsd>,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnOutcome, AgentError> {
        if text.trim().is_empty() {
            return Err(AgentError::EmptyMessage);
        }
        let now = self.clock.now();
        check_budget(&self.store, now, monthly_budget, events).await?;
        let (conversation, context) = self.append_user_turn(text, now).await?;
        let params = build_request(&context)?;
        match self.client.stream(params, cancel, events).await? {
            StreamOutcome::Interrupted { partial, error } => {
                self.record_interrupted(&partial).await?;
                error.map_or(Ok(TurnOutcome::Cancelled), Err)
            }
            StreamOutcome::Completed(message) => self.finish(conversation, *message).await,
        }
    }

    /// Répare la fin de l'historique si besoin, enregistre le message de l'utilisateur puis celui
    /// de la date, et relit la conversation.
    async fn append_user_turn(
        &self,
        text: &str,
        now: Timestamp,
    ) -> Result<(ConversationId, RequestContext), AgentError> {
        let user = encode(&BetaMessageParam::user(text))?;
        let date = encode(&date_message(now))?;
        let configuration = current_configuration();
        self.store
            .run(move |store| {
                let conversation = match store.current_conversation()? {
                    Some(open) => open,
                    None => store.open_conversation(&configuration, now)?,
                };
                let history = store.request_context(conversation)?;
                for repair in repair::repair_messages(history.messages.last())? {
                    store.append_message(conversation, &repair, now)?;
                }
                store.append_message(conversation, &user, now)?;
                store.append_message(conversation, &date, now)?;
                Ok::<_, AgentError>((conversation, store.request_context(conversation)?))
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anthropic::transport::mock::MockHttpClient;
    use serde_json::{Value, json};
    use tokio::sync::mpsc::unbounded_channel;

    use nexus_storage::Role;

    use super::test_helpers::{send, sent_json, sent_messages, stored_roles};
    use super::*;
    use crate::test_support::{mock_agent, now, reply};

    #[tokio::test]
    async fn should_store_user_date_and_assistant_messages_when_turn_completes() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Bonjour !", "end_turn"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "Bonjour").await;

        // Assert
        assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
        assert_eq!(
            stored_roles(&store),
            [Role::User, Role::System, Role::Assistant]
        );
    }

    #[tokio::test]
    async fn should_send_previous_messages_as_prefix_when_each_turn_sent() {
        // Arrange : la troisième requête renvoie la réponse du premier tour, relue en base.
        let mock = MockHttpClient::new();
        for text in ["Un", "Deux", "Trois"] {
            mock.push_message_stream(reply(text, "end_turn"));
        }
        let (mut agent, _store) = mock_agent(&mock);
        send(&mut agent, "Premier").await.expect("premier tour");
        send(&mut agent, "Second").await.expect("second tour");

        // Act
        send(&mut agent, "Troisième").await.expect("troisième tour");

        // Assert
        let requests: Vec<Vec<Value>> = (0..3).map(|index| sent_messages(&mock, index)).collect();
        assert_eq!(requests[1][..requests[0].len()], requests[0][..]);
        assert_eq!(requests[2][..requests[1].len()], requests[1][..]);
    }

    #[tokio::test]
    async fn should_send_identical_system_and_tools_when_second_turn_sent() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Un", "end_turn"));
        mock.push_message_stream(reply("Deux", "end_turn"));
        let (mut agent, _store) = mock_agent(&mock);
        send(&mut agent, "Premier").await.expect("premier tour");

        // Act
        send(&mut agent, "Second").await.expect("second tour");

        // Assert
        let (first, second) = (sent_json(&mock, 0), sent_json(&mock, 1));
        assert_eq!(
            (&first["system"], &first["tools"]),
            (&second["system"], &second["tools"])
        );
    }

    #[tokio::test]
    async fn should_not_store_assistant_message_when_cancelled() {
        // Arrange
        let mock = MockHttpClient::new();
        let (mut agent, store) = mock_agent(&mock);
        let cancel = CancellationToken::new();
        cancel.cancel();
        let (sender, _receiver) = unbounded_channel();

        // Act
        let outcome = agent.send("Bonjour", None, &sender, &cancel).await;

        // Assert
        assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
        assert_eq!(stored_roles(&store), [Role::User, Role::System]);
    }

    #[tokio::test]
    async fn should_follow_date_message_with_assistant_when_turn_follows_cancellation() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Oui", "end_turn"));
        let (mut agent, _store) = mock_agent(&mock);
        let cancel = CancellationToken::new();
        cancel.cancel();
        let (sender, _receiver) = unbounded_channel();
        agent
            .send("Annulé", None, &sender, &cancel)
            .await
            .expect("tour annulé");

        // Act
        let outcome = send(&mut agent, "Encore").await;

        // Assert
        assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
        let roles: Vec<Value> = sent_json(&mock, 0)["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .map(|message| message["role"].clone())
            .collect();
        assert_eq!(
            roles,
            [
                json!("user"),
                json!("system"),
                json!("assistant"),
                json!("user"),
                json!("system")
            ]
        );
    }

    #[tokio::test]
    async fn should_not_call_api_when_budget_exhausted() {
        // Arrange
        let mock = MockHttpClient::new();
        let (mut agent, _store) = mock_agent(&mock);
        let (sender, _receiver) = unbounded_channel();
        let budget = Some(MicroUsd::from_micros(0));

        // Act
        let outcome = agent
            .send("Bonjour", budget, &sender, &CancellationToken::new())
            .await;

        // Assert
        assert!(matches!(outcome, Err(AgentError::BudgetExhausted)));
        assert!(mock.requests().is_empty());
    }

    #[tokio::test]
    async fn should_reject_message_when_text_is_blank() {
        // Arrange
        let mock = MockHttpClient::new();
        let (mut agent, _store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "   ").await;

        // Assert
        assert!(matches!(outcome, Err(AgentError::EmptyMessage)));
    }

    #[tokio::test]
    async fn should_resume_open_conversation_when_one_exists() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Oui", "end_turn"));
        let (mut agent, store) = mock_agent(&mock);
        let opened = agent
            .start_new_conversation()
            .await
            .expect("conversation ouverte");

        // Act
        send(&mut agent, "Bonjour").await.expect("tour terminé");

        // Assert
        let current = store.lock().expect("verrou libre").current_conversation();
        assert_eq!(current.expect("conversation lue"), Some(opened));
    }

    #[tokio::test]
    async fn should_archive_previous_conversation_when_starting_new_one() {
        // Arrange
        let mock = MockHttpClient::new();
        let (mut agent, _store) = mock_agent(&mock);
        let first = agent
            .start_new_conversation()
            .await
            .expect("conversation ouverte");

        // Act
        let second = agent
            .start_new_conversation()
            .await
            .expect("conversation ouverte");

        // Assert
        assert_ne!(first, second);
    }

    #[test]
    fn should_build_agent_when_api_key_given() {
        // Arrange
        let key = SecretString::from("sk-ant-test");
        let store = Arc::new(Mutex::new(
            ProfileStore::open_in_memory().expect("stockage en mémoire"),
        ));
        let clock: Arc<dyn Clock> = Arc::new(nexus_core::FixedClock::new(now()));

        // Act
        let agent = Agent::new(&key, store, clock);

        // Assert
        assert!(agent.is_ok());
    }
}
