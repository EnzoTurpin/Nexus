//! Série d'appels d'outil d'une même réponse, traités un par un dans l'ordre : une seule
//! confirmation à la fois.

use anthropic::types::beta::messages::BetaToolUseBlock;
use nexus_storage::ConversationId;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::tool_call::CallAnswer;
use super::unexecuted::{Answers, Skip};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::settings::TurnSettings;

/// Ce qui a interrompu une série avant son dernier appel.
pub(super) enum Stop {
    Emergency,
    System(AgentError),
}

/// Réponses d'une série, et ce qui l'a interrompue s'il y a lieu.
pub(super) struct Series {
    answers: Answers,
    stop: Option<Stop>,
}

impl Agent {
    /// Répond à chacun de `calls`. Après un arrêt d'urgence ou une erreur système, les appels
    /// restants reçoivent un résultat d'erreur et sont consignés.
    pub(super) async fn answer_calls(
        &self,
        calls: &[BetaToolUseBlock],
        settings: &TurnSettings,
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
            match self.answer_call(call, settings, events, cancel).await {
                Ok(CallAnswer::Answered(result)) => answers.results.push(result),
                Ok(CallAnswer::Cancelled) => stop = Some(Stop::Emergency),
                Err(error) => stop = Some(Stop::System(error)),
            }
            if stop.is_some() {
                break;
            }
        }
        if let Some(stop) = &stop {
            let skip = match stop {
                Stop::Emergency => Skip::EmergencyStop,
                Stop::System(_) => Skip::SystemError,
            };
            let rest = calls.get(answers.results.len()..).unwrap_or_default();
            answers.extend(self.unexecuted(rest, settings, skip));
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
