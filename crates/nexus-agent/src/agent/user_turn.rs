//! Début d'un tour : réparation de l'historique, puis message de l'utilisateur et date.
//!
//! Entre les deux, l'agent peut changer la configuration de la conversation (`reconfigure`).

use std::collections::BTreeMap;

use anthropic::types::beta::messages::BetaMessageParam;
use jiff::Timestamp;
use nexus_storage::{
    ActionOutcome, ConversationId, NewMessage, OutsideContent, ProfileStore, StorageError,
};
use tokio::sync::mpsc::UnboundedSender;

use super::Agent;
use super::call_audit::CallAudit;
use super::repair::{Repair, repair_messages};
use super::turn::TurnState;
use crate::configuration::current_configuration;
use crate::date_message::date_message;
use crate::error::AgentError;
use crate::events::{RestartReason, TurnEvent, emit};
use crate::history::encode;
use crate::request::build_request;

impl Agent {
    /// Ouvre la conversation du tour et répare la fin de son historique si besoin. Un historique
    /// illisible est archivé, l'interface en est prévenue et le tour repart d'une conversation
    /// neuve.
    pub(super) async fn open_and_repair(
        &self,
        now: Timestamp,
        events: &UnboundedSender<TurnEvent>,
    ) -> Result<ConversationId, AgentError> {
        let outside = self
            .store
            .run(|store| match store.current_conversation()? {
                Some(open) => store.outside_content(open),
                None => Ok(OutsideContent::default()),
            })
            .await?;
        let rules = TurnState::starting(outside).guarded(self.settings());
        let policies: BTreeMap<&'static str, CallAudit> = self
            .tools
            .tools()
            .map(|tool| (tool.name(), CallAudit::for_tool(tool, &rules)))
            .collect();
        let configuration = current_configuration(&self.tools);
        let (conversation, restarted) = self
            .store
            .run(move |store| {
                let conversation = match store.current_conversation()? {
                    Some(open) => open,
                    None => store.open_conversation(&configuration, now)?,
                };
                match checked_repair(store, conversation) {
                    Ok(repair) => apply_repair(store, conversation, &repair, &policies, now)?,
                    Err(AgentError::CorruptHistory) => {
                        tracing::warn!("historique illisible : conversation archivée et remplacée");
                        store.archive_conversation(conversation, now)?;
                        let fresh = store.open_conversation(&configuration, now)?;
                        return Ok((fresh, true));
                    }
                    Err(error) => return Err(error),
                }
                Ok((conversation, false))
            })
            .await?;
        if restarted {
            let reason = RestartReason::HistoryUnreadable;
            emit(events, TurnEvent::ConversationRestarted(reason));
        }
        Ok(conversation)
    }

    /// Enregistre le message de l'utilisateur, puis celui de la date.
    pub(super) async fn append_user_turn(
        &self,
        conversation: ConversationId,
        text: &str,
        now: Timestamp,
    ) -> Result<(), AgentError> {
        let turn = [
            encode(&BetaMessageParam::user(text))?,
            encode(&date_message(now))?,
        ];
        self.store
            .run(move |store| append_all(store, conversation, &turn, now))
            .await
    }
}

/// Réparation à appliquer, une fois toute la conversation relue et validée : rien n'est écrit
/// dans un historique illisible.
fn checked_repair(
    store: &ProfileStore,
    conversation: ConversationId,
) -> Result<Repair, AgentError> {
    let context = store
        .request_context(conversation)
        .map_err(unreadable_as_corrupt)?;
    build_request(&context)?;
    repair_messages(context.messages.last())
}

/// Une valeur enregistrée hors de son domaine rend l'historique illisible comme un message mal
/// formé : la conversation est archivée plutôt que de bloquer chaque tour.
fn unreadable_as_corrupt(error: StorageError) -> AgentError {
    match error {
        StorageError::CorruptValue => AgentError::CorruptHistory,
        other => AgentError::Storage(other),
    }
}

/// Consigne les appels orphelins d'outils connus qui ne le sont pas encore, puis ajoute les
/// messages de réparation. Un appel consigné a été exécuté avec son audit, dans une même
/// transaction ; un appel qui ne l'est pas n'a pas été exécuté.
fn apply_repair(
    store: &mut ProfileStore,
    conversation: ConversationId,
    repair: &Repair,
    policies: &BTreeMap<&'static str, CallAudit>,
    now: Timestamp,
) -> Result<(), AgentError> {
    for orphan in &repair.orphans {
        let Some(audit) = policies.get(orphan.name.as_str()) else {
            continue;
        };
        if !store.is_call_audited(&orphan.id)? {
            let entry = audit.entry(&orphan.id, None, ActionOutcome::NotRun);
            store.record_action(&entry, now)?;
        }
    }
    append_all(store, conversation, &repair.messages, now)
}

fn append_all(
    store: &mut ProfileStore,
    conversation: ConversationId,
    messages: &[NewMessage],
    now: Timestamp,
) -> Result<(), AgentError> {
    for message in messages {
        store.append_message(conversation, message, now)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use anthropic::transport::TransportError;
    use anthropic::transport::mock::MockHttpClient;
    use nexus_core::{Capability, Decision, MicroUsd, RiskLevel};
    use nexus_storage::{AuditEntry, Role};
    use serde_json::{Value, json};
    use tokio::sync::mpsc::unbounded_channel;
    use tokio_util::sync::CancellationToken;

    use super::super::test_helpers::{
        approving, audit_records, send_with, sent_messages, stored_roles, tool_agent,
    };
    use super::*;
    use crate::events::TurnEvent;
    use crate::test_support::{mock_agent, now, reply, settings, settings_with_budget};
    use crate::tools::registry::ToolRegistry;

    /// Ouvre une conversation qui finit sur un appel de `remember` resté sans résultat.
    fn crashed_conversation(store: &Mutex<ProfileStore>) {
        let configuration = current_configuration(&ToolRegistry::without_computer());
        let call: BetaMessageParam = serde_json::from_value(json!({
            "role": "assistant",
            "content": [{ "type": "tool_use", "id": "toolu_1", "name": "remember",
                          "input": { "content": "thé" } }]
        }))
        .expect("message valide");
        let mut store = store.lock().expect("verrou libre");
        let conversation = store
            .open_conversation(&configuration, now())
            .expect("conversation ouverte");
        for message in [BetaMessageParam::user("Retiens ça"), call] {
            let message = encode(&message).expect("encodé");
            store
                .append_message(conversation, &message, now())
                .expect("message ajouté");
        }
    }

    #[test]
    fn should_treat_out_of_domain_value_as_corrupt_history_when_reading_conversation() {
        // Arrange
        let error = StorageError::CorruptValue;

        // Act
        let mapped = unreadable_as_corrupt(error);

        // Assert
        assert!(matches!(mapped, AgentError::CorruptHistory));
    }

    #[tokio::test]
    async fn should_audit_orphan_call_as_not_run_when_previous_turn_crashed() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Reprenons.", "end_turn"));
        let (mut agent, store) = tool_agent(&mock, approving());
        crashed_conversation(&store);

        // Act
        send_with(&mut agent, &settings())
            .await
            .expect("tour terminé");

        // Assert
        let audited: Vec<(Option<String>, Decision, ActionOutcome)> = audit_records(&store)
            .into_iter()
            .map(|record| (record.call_id, record.decision, record.outcome))
            .collect();
        assert_eq!(
            audited,
            [(
                Some("toolu_1".to_owned()),
                Decision::Confirm,
                ActionOutcome::NotRun
            )]
        );
    }

    #[tokio::test]
    async fn should_not_audit_orphan_again_when_call_already_audited() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Reprenons.", "end_turn"));
        let (mut agent, store) = tool_agent(&mock, approving());
        crashed_conversation(&store);
        let executed = AuditEntry {
            tool: "remember",
            capability: Capability::Memory,
            risk: RiskLevel::Reversible,
            decision: Decision::Allow,
            user_response: None,
            outcome: ActionOutcome::Succeeded,
            call_id: Some("toolu_1".to_owned()),
        };
        store
            .lock()
            .expect("verrou libre")
            .record_action(&executed, now())
            .expect("action consignée");

        // Act
        send_with(&mut agent, &settings())
            .await
            .expect("tour terminé");

        // Assert
        assert_eq!(audit_records(&store).len(), 1);
    }

    /// Ouvre une conversation dont le dernier message ne se relit plus.
    fn corrupt_conversation(store: &Mutex<ProfileStore>) -> ConversationId {
        let mut store = store.lock().expect("verrou libre");
        let configuration = current_configuration(&ToolRegistry::empty());
        let conversation = store
            .open_conversation(&configuration, now())
            .expect("conversation ouverte");
        let unreadable = NewMessage {
            role: Role::Assistant,
            body: json!({ "role": "robot", "content": 42 }).to_string(),
            search_text: String::new(),
        };
        store
            .append_message(conversation, &unreadable, now())
            .expect("message ajouté");
        conversation
    }

    #[tokio::test]
    async fn should_tell_interface_when_unreadable_history_archived() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Bonjour !", "end_turn"));
        let (mut agent, store) = tool_agent(&mock, approving());
        corrupt_conversation(&store);
        let (sender, mut receiver) = unbounded_channel();

        // Act
        agent
            .send("Bonjour", &sender, &CancellationToken::new())
            .await
            .expect("tour terminé");

        // Assert
        let restarted = TurnEvent::ConversationRestarted(RestartReason::HistoryUnreadable);
        let received: Vec<TurnEvent> = std::iter::from_fn(|| receiver.try_recv().ok()).collect();
        assert!(received.contains(&restarted));
    }

    #[tokio::test]
    async fn should_archive_and_continue_in_new_conversation_when_history_corrupt() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Bonjour !", "end_turn"));
        let (mut agent, store) = tool_agent(&mock, approving());
        let corrupt = corrupt_conversation(&store);

        // Act
        let outcome = send_with(&mut agent, &settings()).await;

        // Assert
        assert!(outcome.is_ok());
        let roles: Vec<Value> = sent_messages(&mock, 0)
            .iter()
            .map(|message| message["role"].clone())
            .collect();
        assert_eq!(roles, [json!("user"), json!("system")]);
        let current = store.lock().expect("verrou libre").current_conversation();
        assert_ne!(current.expect("conversation lue"), Some(corrupt));
    }

    #[tokio::test]
    async fn should_say_message_is_stored_when_turn_fails_afterwards() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_error(TransportError::io("connexion coupée"));
        let (mut agent, store) = mock_agent(&mock);
        let (sender, mut receiver) = unbounded_channel();

        // Act
        let outcome = agent
            .send("Bonjour", &sender, &CancellationToken::new())
            .await;

        // Assert
        assert!(outcome.is_err());
        assert_eq!(receiver.try_recv(), Ok(TurnEvent::MessageStored));
        assert_eq!(stored_roles(&store), [Role::User, Role::System]);
    }

    #[tokio::test]
    async fn should_not_say_message_is_stored_when_budget_exhausted() {
        // Arrange
        let mock = MockHttpClient::new();
        let (mut agent, _store) = mock_agent(&mock);
        let (sender, mut receiver) = unbounded_channel();
        agent.use_settings(settings_with_budget(MicroUsd::from_micros(0)));

        // Act
        let outcome = agent
            .send("Bonjour", &sender, &CancellationToken::new())
            .await;

        // Assert
        assert!(outcome.is_err());
        assert!(receiver.try_recv().is_err());
    }
}
