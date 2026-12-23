//! Agent : mène un tour de conversation, du message de l'utilisateur à la réponse enregistrée.

use std::sync::{Arc, Mutex};

use nexus_core::Clock;
use nexus_storage::{ConversationId, ProfileStore};
use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::budget::check_budget;
use crate::client::ModelClient;
use crate::compaction::COMPACT_AT_INPUT_TOKENS;
use crate::configuration::current_configuration;
use crate::confirmation::Confirmer;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::files::Computer;
use crate::settings::TurnSettings;
use crate::store::SharedStore;
use crate::tools::registry::ToolRegistry;
use compact::needs_compaction;
use retry::Retry;
use turn::TurnState;

#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod audit_tests;
mod call_audit;
#[cfg(test)]
mod cancel_tests;
#[cfg(test)]
mod caution_tests;
mod compact;
#[cfg(test)]
mod compact_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod organize_tests;
mod outcome;
mod outside_call;
mod reconfigure;
#[cfg(test)]
mod reconfigure_tests;
mod repair;
mod retry;
mod series;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod test_helpers;
mod tool_call;
#[cfg(test)]
mod tool_loop_tests;
mod turn;
#[cfg(test)]
mod turn_tests;
mod unexecuted;
mod user_turn;
#[cfg(test)]
mod web_tests;

/// Agent conversationnel d'un profil déverrouillé.
pub struct Agent {
    client: ModelClient,
    store: SharedStore,
    clock: Arc<dyn Clock>,
    tools: ToolRegistry,
    confirmer: Arc<dyn Confirmer>,
    settings: watch::Receiver<TurnSettings>,
    /// Émetteur gardé en vie par les tests, à la place de la session.
    #[cfg(test)]
    settings_sender: Option<watch::Sender<TurnSettings>>,
    compaction_retry: Retry,
    reconfigure_retry: Retry,
}

impl Agent {
    /// Agent qui parle à l'API avec `api_key`, enregistre tout dans `store` et demande à
    /// `confirmer` d'autoriser les actions qui l'exigent. `settings` porte les réglages du profil :
    /// l'agent les relit avant chaque requête et chaque appel d'outil, si bien qu'un budget baissé
    /// ou une capacité retirée s'applique au milieu d'un tour. La session garde l'émetteur tant
    /// que l'agent existe : sans lui, l'agent ne permet plus rien. `computer` donne accès
    /// aux applications et aux fichiers du PC.
    ///
    /// # Errors
    ///
    /// [`AgentError::InvalidApiKey`] si le client de l'API refuse la clé.
    pub fn new(
        api_key: &SecretString,
        store: Arc<Mutex<ProfileStore>>,
        clock: Arc<dyn Clock>,
        confirmer: Arc<dyn Confirmer>,
        settings: watch::Receiver<TurnSettings>,
        computer: &Computer,
    ) -> Result<Self, AgentError> {
        Ok(Self::with_client(
            ModelClient::new(api_key)?,
            store,
            clock,
            ToolRegistry::standard(computer)?,
            confirmer,
            settings,
        ))
    }

    pub(crate) fn with_client(
        client: ModelClient,
        store: Arc<Mutex<ProfileStore>>,
        clock: Arc<dyn Clock>,
        tools: ToolRegistry,
        confirmer: Arc<dyn Confirmer>,
        settings: watch::Receiver<TurnSettings>,
    ) -> Self {
        Self {
            client,
            store: SharedStore::new(store),
            clock,
            tools,
            confirmer,
            settings,
            #[cfg(test)]
            settings_sender: None,
            compaction_retry: Retry::default(),
            reconfigure_retry: Retry::default(),
        }
    }

    /// Agent branché sur le faux serveur `mock` du SDK, avec les outils standard, sans nouvelle
    /// tentative ni attente : pour les tests des crates qui pilotent l'agent.
    ///
    /// # Errors
    ///
    /// [`AgentError::DuplicateTool`] si le registre standard est incohérent.
    #[cfg(feature = "test-util")]
    pub fn with_mock(
        mock: &anthropic::transport::mock::MockHttpClient,
        store: Arc<Mutex<ProfileStore>>,
        clock: Arc<dyn Clock>,
        confirmer: Arc<dyn Confirmer>,
        settings: watch::Receiver<TurnSettings>,
        computer: &Computer,
    ) -> Result<Self, AgentError> {
        let client = anthropic::Client::builder()
            .api_key("test-key")
            .http_client(mock.clone())
            .async_sleep(anthropic::transport::mock::InstantSleep::new())
            .max_retries(0)
            .build()
            .map_err(|_| AgentError::InvalidApiKey)?;
        Ok(Self::with_client(
            ModelClient::from_client(client),
            store,
            clock,
            ToolRegistry::standard(computer)?,
            confirmer,
            settings,
        ))
    }

    /// Archive la conversation ouverte, s'il y en a une, et en ouvre une nouvelle.
    ///
    /// # Errors
    ///
    /// [`AgentError::Storage`] ou [`AgentError::StoreUnavailable`] si le stockage échoue.
    pub async fn start_new_conversation(&mut self) -> Result<ConversationId, AgentError> {
        let now = self.clock.now();
        let configuration = current_configuration(&self.tools);
        self.store
            .run(move |store| {
                if let Some(open) = store.current_conversation()? {
                    store.archive_conversation(open, now)?;
                }
                store.open_conversation(&configuration, now)
            })
            .await
    }

    /// Envoie `text` à Claude, exécute les outils qu'il appelle et relaie sa réponse dans
    /// `events`.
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
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnOutcome, AgentError> {
        if text.trim().is_empty() {
            return Err(AgentError::EmptyMessage);
        }
        let now = self.clock.now();
        check_budget(&self.store, now, self.settings().monthly_budget, events).await?;
        let conversation = self.open_and_repair(now, events).await?;
        let reconfigured = self.reconfigure(conversation, events, cancel);
        let Some(conversation) = reconfigured.await? else {
            // Arrêt pendant le changement de configuration : le message n'est pas enregistré.
            return Ok(TurnOutcome::Cancelled);
        };
        // Le résumé a pu durer une minute : la date du message est relue.
        self.append_user_turn(conversation, text, self.clock.now())
            .await?;
        let outside = self
            .store
            .run(move |store| store.outside_content(conversation))
            .await?;
        let mut state = TurnState::starting(outside);
        let outcome = self
            .run_turn(conversation, &mut state, events, cancel)
            .await?;
        let threshold = self
            .compaction_retry
            .threshold(conversation, COMPACT_AT_INPUT_TOKENS);
        if needs_compaction(outcome, &state, threshold) {
            let tokens = state.last_context_tokens();
            self.compact_after_turn(conversation, tokens, events, cancel)
                .await;
        }
        Ok(outcome)
    }

    /// Réglages du profil à cet instant : la session peut les changer pendant un tour. Une
    /// session fermée ne permet plus rien : le tour s'arrête à la vérification suivante.
    fn settings(&self) -> TurnSettings {
        if self.settings.has_changed().is_err() {
            tracing::warn!("session fermée : réglages du profil retirés");
            return TurnSettings::closed();
        }
        *self.settings.borrow()
    }

    /// Remplace les réglages relus par l'agent, comme le ferait la session.
    #[cfg(test)]
    pub(crate) fn use_settings(&mut self, settings: TurnSettings) {
        let (sender, receiver) = watch::channel(settings);
        self.settings = receiver;
        self.settings_sender = Some(sender);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anthropic::transport::mock::MockHttpClient;
    use serde_json::{Value, json};
    use tokio::sync::mpsc::unbounded_channel;

    use nexus_core::MicroUsd;
    use nexus_storage::Role;

    use super::test_helpers::{send, sent_json, sent_messages, stored_roles};
    use super::*;
    use crate::confirmation::ConfirmationAnswer;
    use crate::test_support::{
        FakeConfirmer, mock_agent, now, reply, settings, settings_with_budget,
    };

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
        let outcome = agent.send("Bonjour", &sender, &cancel).await;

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
            .send("Annulé", &sender, &cancel)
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
        agent.use_settings(settings_with_budget(MicroUsd::from_micros(0)));

        // Act
        let outcome = agent
            .send("Bonjour", &sender, &CancellationToken::new())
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
        let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));

        // Act
        let (_settings, receiver) = tokio::sync::watch::channel(settings());
        let agent = Agent::new(&key, store, clock, confirmer, receiver, &Computer::none());

        // Assert
        assert!(agent.is_ok());
    }
}
