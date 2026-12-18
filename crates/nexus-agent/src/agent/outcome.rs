//! Fin d'un tour : enregistrement de la réponse et de son coût, refus et interruptions.

use anthropic::types::beta::messages::{
    BetaMessage, BetaMessageParam, BetaStopReason, BetaToolUseBlock,
};
use nexus_storage::{ConversationId, UsageRecord};

use super::Agent;
use crate::client::Partial;
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::history::{drop_refused_blocks, encode, reply_param, tool_results_message};
use crate::model::MODEL;
use crate::usage::{estimated_records, usage_records};

/// Résultat donné aux appels d'outil d'une réponse coupée par sa longueur maximale.
const TRUNCATED_CALL: &str =
    "Réponse coupée par sa longueur maximale : cet appel n'a pas été exécuté.";

/// Suite d'une réponse complète.
pub(super) enum Step {
    /// Le tour est fini.
    Done(TurnOutcome),
    /// Claude attend les résultats de ces appels d'outil.
    Calls(Vec<BetaToolUseBlock>),
}

impl Agent {
    /// Enregistre le coût et la réponse `message`, puis dit si le tour continue.
    pub(super) async fn settle(
        &self,
        conversation: ConversationId,
        mut message: BetaMessage,
    ) -> Result<Step, AgentError> {
        // Une consommation illisible ne doit pas faire perdre une réponse déjà payée.
        match usage_records(&message.usage, MODEL.as_str(), message.model.as_str()) {
            Ok(records) => self.save_usage(records).await?,
            Err(error) => tracing::warn!(%error, "consommation de la réponse illisible"),
        }
        let stop_reason = message.stop_reason.clone();
        if stop_reason == Some(BetaStopReason::Refusal) {
            return self.archive_refused(conversation).await.map(Step::Done);
        }
        drop_refused_blocks(&mut message);
        let calls: Vec<BetaToolUseBlock> = message.tool_uses().cloned().collect();
        // La réponse est enregistrée avant tout appel : un plantage pendant un outil laisse des
        // appels sans résultat, que le tour suivant répare.
        self.append(conversation, &reply_param(message)).await?;
        match stop_reason {
            Some(BetaStopReason::ToolUse) if !calls.is_empty() => Ok(Step::Calls(calls)),
            Some(BetaStopReason::EndTurn | BetaStopReason::StopSequence) if calls.is_empty() => {
                Ok(Step::Done(TurnOutcome::Completed))
            }
            Some(BetaStopReason::MaxTokens) => {
                self.answer_with_error(conversation, &calls, TRUNCATED_CALL)
                    .await?;
                Ok(Step::Done(TurnOutcome::Truncated))
            }
            other => {
                tracing::warn!(stop_reason = ?other, calls = calls.len(), "raison d'arrêt inattendue");
                Err(AgentError::InvalidResponse)
            }
        }
    }

    /// Répond à chacun de `calls` par le résultat d'erreur `message`, s'il y en a.
    pub(super) async fn answer_with_error(
        &self,
        conversation: ConversationId,
        calls: &[BetaToolUseBlock],
        message: &str,
    ) -> Result<(), AgentError> {
        if calls.is_empty() {
            return Ok(());
        }
        let results = calls
            .iter()
            .map(|call| call.error_result(message))
            .collect();
        self.append(conversation, &tool_results_message(results))
            .await
    }

    /// Ajoute `message` à la conversation.
    pub(super) async fn append(
        &self,
        conversation: ConversationId,
        message: &BetaMessageParam,
    ) -> Result<(), AgentError> {
        let message = encode(message)?;
        let now = self.clock.now();
        self.store
            .run(move |store| store.append_message(conversation, &message, now))
            .await?;
        Ok(())
    }

    /// Archive la conversation refusée : l'historique est en ajout seul, et le message refusé,
    /// renvoyé à chaque tour suivant, ferait sans doute refuser chacun d'eux, à chaque fois payé.
    async fn archive_refused(
        &self,
        conversation: ConversationId,
    ) -> Result<TurnOutcome, AgentError> {
        let now = self.clock.now();
        self.store
            .run(move |store| store.archive_conversation(conversation, now))
            .await?;
        tracing::info!("conversation archivée après un refus");
        Ok(TurnOutcome::Refused)
    }

    /// Enregistre le coût estimé d'une réponse interrompue (ADR-0012).
    pub(super) async fn record_interrupted(&self, partial: &Partial) -> Result<(), AgentError> {
        let records = estimated_records(partial)?;
        if records.is_empty() {
            return Ok(());
        }
        self.save_usage(records).await
    }

    async fn save_usage(&self, records: Vec<UsageRecord>) -> Result<(), AgentError> {
        let now = self.clock.now();
        self.store
            .run(move |store| {
                records
                    .iter()
                    .try_for_each(|record| store.record_usage(record, now))
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use anthropic::transport::TransportError;
    use anthropic::transport::mock::MockHttpClient;
    use nexus_core::MicroUsd;
    use nexus_storage::Role;
    use serde_json::json;
    use tokio::sync::mpsc::unbounded_channel;
    use tokio_util::sync::CancellationToken;

    use super::super::test_helpers::{monthly_spend, send, sent_json, stored_roles};
    use super::*;
    use crate::test_support::{
        agent_with, mock_agent, mock_client_with_timer, push_open_stream, reply, reply_events,
        reply_events_with_usage, settings,
    };

    #[tokio::test]
    async fn should_record_estimated_usage_when_cancelled_during_reply() {
        // Arrange
        let mock = MockHttpClient::new();
        push_open_stream(&mock, "Début");
        let (mut agent, store) = agent_with(mock_client_with_timer(&mock));
        let cancel = CancellationToken::new();
        let (sender, mut receiver) = unbounded_channel();
        let canceller = cancel.clone();
        let watcher = tokio::spawn(async move {
            if receiver.recv().await.is_some() {
                canceller.cancel();
            }
        });

        // Act
        let outcome = agent.send("Bonjour", &settings(), &sender, &cancel).await;

        // Assert
        watcher.await.expect("surveillance terminée");
        assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
        // 1 000 jetons d'entrée à 4 $ par million, plus la sortie estimée.
        assert!(monthly_spend(&store) >= MicroUsd::from_micros(4_020));
    }

    #[tokio::test]
    async fn should_not_store_assistant_message_when_refused() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("", "refusal"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "Bonjour").await;

        // Assert
        assert!(matches!(outcome, Ok(TurnOutcome::Refused)));
        let current = store.lock().expect("verrou libre").current_conversation();
        assert_eq!(current.expect("conversation lue"), None);
    }

    #[tokio::test]
    async fn should_start_fresh_conversation_when_turn_follows_refusal() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("", "refusal"));
        mock.push_message_stream(reply("Oui", "end_turn"));
        let (mut agent, _store) = mock_agent(&mock);
        send(&mut agent, "Message refusé")
            .await
            .expect("tour refusé");

        // Act
        send(&mut agent, "Autre sujet").await.expect("tour terminé");

        // Assert
        let messages = sent_json(&mock, 1)["messages"].clone();
        assert_eq!(messages.as_array().map(Vec::len), Some(2));
        assert_eq!(messages[0]["content"], "Autre sujet");
    }

    #[tokio::test]
    async fn should_record_usage_and_fail_when_stream_breaks_during_reply() {
        // Arrange
        let mock = MockHttpClient::new();
        let mut events = reply_events("Début");
        events.truncate(3);
        mock.push_events_then_error(events, TransportError::io("connexion coupée"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "Bonjour").await;

        // Assert : 1 000 jetons d'entrée à 4 $ par million, au minimum.
        assert!(outcome.is_err());
        assert!(monthly_spend(&store) >= MicroUsd::from_micros(4_000));
        assert_eq!(stored_roles(&store), [Role::User, Role::System]);
    }

    #[tokio::test]
    async fn should_bill_each_streamed_iteration_at_its_model_tariff_when_turn_fell_back() {
        // Arrange : 1 000 jetons d'entrée et 10 de sortie sur Opus 5.5 (4 200 µ$), puis 1 million
        // de jetons de sortie sur Sonnet 5.5 (10 $).
        let usage = json!({ "output_tokens": 1_000_010, "iterations": [
            { "type": "message", "model": "claude-opus-5-5", "input_tokens": 1_000,
              "output_tokens": 10, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
            { "type": "fallback_message", "model": "claude-sonnet-5-5", "input_tokens": 0,
              "output_tokens": 1_000_000, "cache_creation_input_tokens": 0,
              "cache_read_input_tokens": 0 }
        ] });
        let mock = MockHttpClient::new();
        mock.push_events(reply_events_with_usage("Oui", usage));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        send(&mut agent, "Bonjour").await.expect("tour terminé");

        // Assert
        assert_eq!(monthly_spend(&store), MicroUsd::from_micros(10_004_200));
    }

    #[tokio::test]
    async fn should_store_reply_when_max_tokens_reached() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Une réponse coupée", "max_tokens"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "Raconte").await;

        // Assert
        assert!(matches!(outcome, Ok(TurnOutcome::Truncated)));
        assert_eq!(
            stored_roles(&store),
            [Role::User, Role::System, Role::Assistant]
        );
    }

    #[tokio::test]
    async fn should_record_usage_when_turn_completes() {
        // Arrange : 1 000 jetons d'entrée à 4 $ et 100 de sortie à 20 $ par million.
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Oui", "end_turn"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        send(&mut agent, "Bonjour").await.expect("tour terminé");

        // Assert
        assert_eq!(monthly_spend(&store), MicroUsd::from_micros(6_000));
    }

    #[tokio::test]
    async fn should_fail_and_still_record_usage_when_stop_reason_is_unexpected() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Je reprends", "pause_turn"));
        let (mut agent, store) = mock_agent(&mock);

        // Act
        let outcome = send(&mut agent, "Bonjour").await;

        // Assert
        assert!(matches!(outcome, Err(AgentError::InvalidResponse)));
        assert_eq!(monthly_spend(&store), MicroUsd::from_micros(6_000));
    }
}
