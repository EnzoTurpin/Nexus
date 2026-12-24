//! Série d'appels d'outil d'une même réponse, traités un par un dans l'ordre : une seule
//! confirmation à la fois.

use anthropic::types::beta::messages::BetaToolUseBlock;
use nexus_storage::ConversationId;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::tool_call::CallAnswer;
use super::turn::TurnState;
use super::unexecuted::{Answers, Skip};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::plan::PLAN_TOOL;

/// Nombre maximal d'appels exécutés dans une réponse : au-delà, l'utilisateur risque de
/// confirmer par lassitude.
pub(super) const MAX_CALLS_PER_REPLY: usize = 8;

/// Ce qui a interrompu une série avant son dernier appel.
pub(super) enum Stop {
    Emergency,
    System(AgentError),
}

impl Stop {
    /// Raison donnée aux appels que l'arrêt laisse sans exécution.
    pub(super) const fn skip(&self) -> Skip {
        match self {
            Self::Emergency => Skip::EmergencyStop,
            Self::System(_) => Skip::SystemError,
        }
    }
}

/// Réponses d'une série, et ce qui l'a interrompue s'il y a lieu.
pub(super) struct Series {
    answers: Answers,
    stop: Option<Stop>,
}

impl Agent {
    /// Répond à chacun de `calls`, dans la limite de [`MAX_CALLS_PER_REPLY`]. Les appels en
    /// trop, et ceux qui restent après un arrêt d'urgence ou une erreur système, reçoivent un
    /// résultat d'erreur et sont consignés.
    pub(super) async fn answer_calls(
        &self,
        calls: &[BetaToolUseBlock],
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Series {
        let (kept, extra) = calls.split_at(kept_calls(calls));
        let mut series = self.answer_in_order(kept, state, events, cancel).await;
        // Une seule lecture des réglages : tous les appels laissés de côté par un même arrêt
        // reçoivent la même décision.
        let settings = state.guarded(self.settings());
        series.answers.outside_content = state.outside();
        if let Some(stop) = &series.stop {
            let rest = kept.get(series.answers.results.len()..).unwrap_or_default();
            let skipped = self.unexecuted(rest, stop.skip(), &settings);
            series.answers.extend(skipped);
        }
        if !extra.is_empty() {
            tracing::warn!(
                extra = extra.len(),
                "trop d'appels d'outil dans une réponse"
            );
            // Après un arrêt, les appels en trop suivent le sort des autres appels restants.
            let skip = series.stop.as_ref().map_or(Skip::TooManyCalls, Stop::skip);
            let skipped = self.unexecuted(extra, skip, &settings);
            series.answers.extend(skipped);
        }
        series
    }

    async fn answer_in_order(
        &self,
        calls: &[BetaToolUseBlock],
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Series {
        let mut answers = Answers::default();
        let mut stop = None;
        for call in calls {
            if cancel.is_cancelled() {
                stop = Some(Stop::Emergency);
                break;
            }
            if call.name == PLAN_TOOL {
                match self.follow_plan(call, state, events).await {
                    Ok(result) => answers.results.push(result),
                    Err(error) => {
                        stop = Some(Stop::System(error));
                        break;
                    }
                }
                continue;
            }
            match self.answer_call(call, state, events, cancel).await {
                Ok(CallAnswer::Answered(result)) => answers.results.push(result),
                Ok(CallAnswer::Cancelled) => stop = Some(Stop::Emergency),
                Ok(CallAnswer::Halted { result, stop: halt }) => {
                    answers.results.push(result);
                    stop = Some(halt);
                }
                Err(error) => stop = Some(Stop::System(error)),
            }
            if stop.is_some() {
                break;
            }
        }
        Series { answers, stop }
    }

    /// Enregistre les réponses de la série, puis dit si le tour s'arrête : une erreur système
    /// remonte, un arrêt d'urgence annule le tour avant toute nouvelle requête.
    pub(super) async fn finish_series(
        &self,
        conversation: ConversationId,
        series: Series,
        cancel: &CancellationToken,
    ) -> Result<Option<TurnOutcome>, AgentError> {
        let written = self.write_answers(conversation, series.answers).await;
        match series.stop {
            Some(Stop::System(error)) => {
                if let Err(lost) = written {
                    tracing::error!(%lost, "résultats d'outil non enregistrés après une erreur");
                }
                Err(error)
            }
            stop => {
                written?;
                let stopped = stop.is_some() || cancel.is_cancelled();
                Ok(stopped.then_some(TurnOutcome::Cancelled))
            }
        }
    }
}

/// Nombre des premiers appels traités : ceux du plan, sans effet, ne comptent pas dans la limite.
fn kept_calls(calls: &[BetaToolUseBlock]) -> usize {
    let mut actions = calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name != PLAN_TOOL);
    actions
        .nth(MAX_CALLS_PER_REPLY)
        .map_or(calls.len(), |(first_extra, _)| first_extra)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anthropic::transport::mock::MockHttpClient;
    use nexus_core::{Capability, Decision, RiskLevel};
    use nexus_storage::{ActionOutcome, AuditEntry, ProfileStore, Role};
    use serde_json::json;

    use super::super::test_helpers::{approving, calling, stored_roles, tool_agent};
    use super::*;
    use crate::configuration::current_configuration;
    use crate::history::encode;
    use crate::test_support::{now, settings};
    use crate::tools::registry::ToolRegistry;

    /// Agent et conversation ouverte qui finit par trois appels de `search_memories`.
    fn agent_with_calls() -> (
        Agent,
        Arc<Mutex<ProfileStore>>,
        ConversationId,
        Vec<BetaToolUseBlock>,
    ) {
        let (agent, store) = tool_agent(&MockHttpClient::new(), approving());
        let reply = calling(
            &[
                ("toolu_1", "search_memories", json!({ "query": "thé" })),
                ("toolu_2", "search_memories", json!({ "query": "café" })),
                ("toolu_3", "search_memories", json!({ "query": "jus" })),
            ],
            "tool_use",
        );
        let calls: Vec<BetaToolUseBlock> = reply.tool_uses().cloned().collect();
        let configuration = current_configuration(&ToolRegistry::without_computer());
        let conversation = {
            let mut store = store.lock().expect("verrou libre");
            let conversation = store
                .open_conversation(&configuration, now())
                .expect("conversation ouverte");
            let message = encode(&reply.into()).expect("encodé");
            store
                .append_message(conversation, &message, now())
                .expect("message ajouté");
            conversation
        };
        (agent, store, conversation, calls)
    }

    #[tokio::test]
    async fn should_keep_results_and_return_original_error_when_system_error_stops_series() {
        // Arrange
        let (agent, store, conversation, calls) = agent_with_calls();
        let mut answers = Answers::default();
        answers.results.push(calls[0].result("[]"));
        answers.extend(agent.unexecuted(
            &calls[1..],
            Skip::SystemError,
            &TurnState::default().guarded(settings()),
        ));
        let series = Series {
            answers,
            stop: Some(Stop::System(AgentError::InvalidResponse)),
        };

        // Act
        let outcome = agent
            .finish_series(conversation, series, &CancellationToken::new())
            .await;

        // Assert
        assert!(matches!(outcome, Err(AgentError::InvalidResponse)));
        assert_eq!(stored_roles(&store).last(), Some(&Role::User));
    }

    #[tokio::test]
    async fn should_return_original_error_when_results_cannot_be_written() {
        // Arrange
        let (agent, store, conversation, calls) = agent_with_calls();
        let refused = AuditEntry {
            tool: "search_memories",
            capability: Capability::Memory,
            risk: RiskLevel::Read,
            decision: Decision::Deny,
            user_response: None,
            outcome: ActionOutcome::Succeeded,
            call_id: None,
        };
        let answers = Answers {
            results: vec![calls[0].error_result("Erreur interne")],
            entries: vec![refused],
            ..Answers::default()
        };
        let series = Series {
            answers,
            stop: Some(Stop::System(AgentError::InvalidResponse)),
        };

        // Act
        let outcome = agent
            .finish_series(conversation, series, &CancellationToken::new())
            .await;

        // Assert
        assert!(matches!(outcome, Err(AgentError::InvalidResponse)));
        assert_eq!(stored_roles(&store).last(), Some(&Role::Assistant));
    }

    #[test]
    fn should_keep_eight_actions_when_reply_also_updates_plan() {
        // Arrange
        let mut inputs = vec![("toolu_0", PLAN_TOOL, json!({}))];
        inputs.extend((0..=MAX_CALLS_PER_REPLY).map(|_| ("toolu_1", "remember", json!({}))));
        let calls: Vec<BetaToolUseBlock> =
            calling(&inputs, "tool_use").tool_uses().cloned().collect();

        // Act
        let kept = kept_calls(&calls);

        // Assert
        assert_eq!(kept, MAX_CALLS_PER_REPLY + 1);
    }

    #[tokio::test]
    async fn should_cancel_extra_calls_when_emergency_stop_precedes_cap() {
        // Arrange
        let (agent, _store) = tool_agent(&MockHttpClient::new(), approving());
        let ids: Vec<String> = (1..=MAX_CALLS_PER_REPLY + 1)
            .map(|i| format!("toolu_{i}"))
            .collect();
        let reply = calling(
            &ids.iter()
                .map(|id| (id.as_str(), "search_memories", json!({ "query": "thé" })))
                .collect::<Vec<_>>(),
            "tool_use",
        );
        let calls: Vec<BetaToolUseBlock> = reply.tool_uses().cloned().collect();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();

        // Act
        let series = agent
            .answer_calls(&calls, &mut TurnState::default(), &sender, &cancel)
            .await;

        // Assert
        let outcomes: Vec<ActionOutcome> = series
            .answers
            .entries
            .iter()
            .map(|entry| entry.outcome)
            .collect();
        assert_eq!(
            outcomes,
            vec![ActionOutcome::Cancelled; MAX_CALLS_PER_REPLY + 1]
        );
    }
}
