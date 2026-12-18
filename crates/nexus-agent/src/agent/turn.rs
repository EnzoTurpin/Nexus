//! Boucle d'un tour : requête, appels d'outil, requête suivante, jusqu'à la réponse finale.

use anthropic::types::beta::messages::{BetaToolResultBlockParam, BetaToolUseBlock};
use nexus_storage::ConversationId;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::outcome::Step;
use super::repair::INTERRUPTED_CALL;
use super::tool_call::CallAnswer;
use crate::budget::check_budget;
use crate::client::StreamOutcome;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::history::tool_results_message;
use crate::request::build_request;
use crate::settings::TurnSettings;

/// Nombre maximal de séries d'appels d'outil dans un tour : borne le coût d'un tour qui boucle.
pub(super) const MAX_TOOL_ITERATIONS: usize = 10;

const TOOL_LIMIT_REACHED: &str = "Limite d'appels d'outil atteinte pour ce message : cet appel \
n'a pas été exécuté. Réponds avec ce que tu sais déjà.";

impl Agent {
    /// Mène le tour jusqu'à sa fin ; le message de l'utilisateur est déjà enregistré.
    pub(super) async fn run_turn(
        &self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnOutcome, AgentError> {
        let mut iterations = 0;
        loop {
            if iterations > 0 {
                // Chaque requête coûte : le budget est revérifié avant chacune.
                check_budget(
                    &self.store,
                    self.clock.now(),
                    settings.monthly_budget,
                    events,
                )
                .await?;
            }
            let context = self
                .store
                .run(move |store| store.request_context(conversation))
                .await?;
            let message = match self
                .client
                .stream(build_request(&context)?, cancel, events)
                .await?
            {
                StreamOutcome::Completed(message) => *message,
                StreamOutcome::Interrupted { partial, error } => {
                    self.record_interrupted(&partial).await?;
                    return error.map_or(Ok(TurnOutcome::Cancelled), Err);
                }
            };
            let calls = match self.settle(conversation, message).await? {
                Step::Done(outcome) => return Ok(outcome),
                Step::Calls(calls) => calls,
            };
            if iterations == MAX_TOOL_ITERATIONS {
                tracing::warn!("limite d'appels d'outil atteinte");
                self.answer_with_error(conversation, &calls, TOOL_LIMIT_REACHED)
                    .await?;
                return Ok(TurnOutcome::ToolLimitReached);
            }
            iterations += 1;
            let (results, cancelled) = self.answer_calls(&calls, settings, events, cancel).await?;
            self.append(conversation, &tool_results_message(results))
                .await?;
            if cancelled {
                return Ok(TurnOutcome::Cancelled);
            }
        }
    }

    /// Répond aux appels un par un, dans l'ordre : une seule confirmation à la fois. Après un
    /// arrêt d'urgence, les appels restants reçoivent un résultat d'erreur.
    async fn answer_calls(
        &self,
        calls: &[BetaToolUseBlock],
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<(Vec<BetaToolResultBlockParam>, bool), AgentError> {
        let mut results = Vec::with_capacity(calls.len());
        for call in calls {
            if cancel.is_cancelled() {
                break;
            }
            match self.answer_call(call, settings, events, cancel).await? {
                CallAnswer::Answered(result) => results.push(result),
                CallAnswer::Cancelled => break,
            }
        }
        let cancelled = results.len() < calls.len();
        let remaining = calls.get(results.len()..).unwrap_or_default();
        results.extend(
            remaining
                .iter()
                .map(|call| call.error_result(INTERRUPTED_CALL)),
        );
        Ok((results, cancelled))
    }
}
