//! Appels qui lisent ou agissent hors de la base (ADR-0017, D5) : l'intention d'agir est
//! consignée avant l'effet, puis l'issue. Une transaction ne pourrait pas annuler cet effet.

use std::ops::ControlFlow;
use std::sync::Arc;

use anthropic::types::beta::messages::BetaToolUseBlock;
use nexus_storage::{ActionOutcome, MemorySource, UserResponse};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::call_audit::CallAudit;
use super::repair::INTERRUPTED_CALL;
use super::series::Stop;
use super::tool_call::CallAnswer;
use super::turn::TurnState;
use crate::budget::SpendCap;
use crate::error::AgentError;
use crate::events::TurnEvent;
use crate::side::SideRequests;
use crate::tools::{PreparedCall, ToolContext, ToolError};

/// Ce qui relie un appel au tour : ses événements et son arrêt.
#[derive(Clone, Copy)]
pub(super) struct TurnLink<'a> {
    pub(super) events: &'a UnboundedSender<TurnEvent>,
    pub(super) cancel: &'a CancellationToken,
    /// Plafond de la routine en cours, s'il y en a une.
    pub(super) cap: Option<SpendCap>,
    /// Plafond de la tâche suivie par un plan, s'il y en a une.
    pub(super) task_cap: Option<SpendCap>,
    /// Provenance d'un souvenir écrit pendant ce tour.
    pub(super) memory_source: MemorySource,
}

/// Ce que le journal retient d'un appel, avec la réponse de l'utilisateur.
type AuditedCall<'a> = (&'a CallAudit, Option<UserResponse>);

impl Agent {
    /// Ce dont un appel a besoin hors de sa transaction.
    pub(super) fn tool_context(&self, link: TurnLink<'_>) -> ToolContext {
        ToolContext {
            store: self.store.clone(),
            now: self.clock.now(),
            settings: self.settings.clone(),
            side: SideRequests {
                client: self.client.clone(),
                store: self.store.clone(),
                clock: Arc::clone(&self.clock),
                monthly_budget: self.settings().monthly_budget,
                cap: link.cap,
                task_cap: link.task_cap,
                cancel: link.cancel.clone(),
            },
            confirmer: Arc::clone(&self.confirmer),
            events: link.events.clone(),
            memory_source: link.memory_source,
        }
    }

    /// Laisse l'appel lire ce qui n'est pas dans la base. Rend la réponse s'il s'arrête là.
    /// Un appel qui envoie un texte à l'extérieur consigne d'abord son intention, et l'arrêt d'urgence
    /// attend qu'il ait enregistré son coût.
    pub(super) async fn gather(
        &self,
        (audit, user_response): AuditedCall<'_>,
        call: &BetaToolUseBlock,
        prepared: &mut dyn PreparedCall,
        link: TurnLink<'_>,
    ) -> Result<ControlFlow<CallAnswer>, AgentError> {
        let context = self.tool_context(link);
        let cancel = link.cancel;
        if audit.sends_out
            && let Err(error) = prepared.check(&context).await
        {
            tracing::warn!(tool = audit.tool, %error, "envoi refusé");
            let message = error.message_for_model();
            let answer = self.not_run(audit, user_response, call, &message);
            return Ok(ControlFlow::Break(answer.await?));
        }
        let gathered = if audit.sends_out {
            self.record_action(audit.entry(&call.id, user_response, ActionOutcome::Started))
                .await?;
            let gathered = prepared.gather(&context).await;
            (!cancel.is_cancelled()).then_some(gathered)
        } else {
            tokio::select! {
                biased;
                () = cancel.cancelled() => None,
                gathered = prepared.gather(&context) => Some(gathered),
            }
        };
        let answer = match gathered {
            Some(Ok(())) => return Ok(ControlFlow::Continue(())),
            Some(Err(error)) => {
                tracing::warn!(tool = audit.tool, %error, "outil non exécuté");
                let message = error.message_for_model();
                self.unfinished(audit, user_response, call, &message)
                    .await?
            }
            // Un appel qui envoie a pu aussi agir avant l'arrêt : son issue est inconnue.
            None if audit.sends_out => {
                self.record_action(audit.entry(&call.id, user_response, ActionOutcome::Cancelled))
                    .await?;
                CallAnswer::Halted {
                    result: call.error_result(INTERRUPTED_CALL),
                    stop: Stop::Emergency,
                }
            }
            None => self.cancelled_call(audit, user_response, call).await?,
        };
        Ok(ControlFlow::Break(answer))
    }

    /// Consigne un appel arrêté après sa lecture : « échoué » s'il a pu envoyer un texte, « non exécuté »
    /// sinon.
    pub(super) async fn unfinished(
        &self,
        audit: &CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        message: &str,
    ) -> Result<CallAnswer, AgentError> {
        if !audit.sends_out {
            return self.not_run(audit, user_response, call, message).await;
        }
        self.record_action(audit.entry(&call.id, user_response, ActionOutcome::Failed))
            .await?;
        Ok(CallAnswer::Answered(call.error_result(message)))
    }

    /// Agit hors de la base, si l'appel le demande. Rend la réponse quand l'appel s'arrête là ;
    /// sinon dit si un effet a eu lieu, et `execute` consigne l'issue. Chaque tentative compte
    /// dans la limite de l'outil.
    pub(super) async fn act_outside(
        &self,
        (audit, user_response): AuditedCall<'_>,
        call: &BetaToolUseBlock,
        prepared: &dyn PreparedCall,
        state: &mut TurnState,
        cancel: &CancellationToken,
    ) -> Result<ControlFlow<CallAnswer, bool>, AgentError> {
        let Some(effect) = prepared.outside(cancel) else {
            return Ok(ControlFlow::Continue(false));
        };
        // Sans trace de l'intention, rien ne se fait : l'erreur arrête le tour.
        self.record_action(audit.entry(&call.id, user_response, ActionOutcome::Started))
            .await?;
        state.record_execution(audit.tool);
        let done = if prepared.settles() {
            Some(effect.await)
        } else {
            tokio::select! {
                biased;
                () = cancel.cancelled() => None,
                done = effect => Some(done),
            }
        };
        let (outcome, answer) = match done {
            Some(Ok(())) => return Ok(ControlFlow::Continue(true)),
            Some(Err(error)) if !matches!(error, ToolError::Cancelled) => {
                tracing::warn!(tool = audit.tool, %error, "échec d'un outil");
                if matches!(error, ToolError::Declined) {
                    state.close(audit.tool);
                }
                let result = call.error_result(error.message_for_model());
                (ActionOutcome::Failed, CallAnswer::Answered(result))
            }
            Some(Err(_)) | None => (
                ActionOutcome::Cancelled,
                CallAnswer::Halted {
                    result: call.error_result(INTERRUPTED_CALL),
                    stop: Stop::Emergency,
                },
            ),
        };
        let entry = audit.entry(&call.id, user_response, outcome);
        let answer = match self.record_action(entry).await {
            Ok(()) => answer,
            Err(error) => unrecorded(call, error),
        };
        Ok(ControlFlow::Break(answer))
    }
}

/// Appel dont l'intention est consignée, mais pas l'issue : la série s'arrête sur l'erreur, et
/// Claude apprend que l'issue est inconnue.
pub(super) fn unrecorded(call: &BetaToolUseBlock, error: AgentError) -> CallAnswer {
    CallAnswer::Halted {
        result: call.error_result(INTERRUPTED_CALL),
        stop: Stop::System(error),
    }
}
