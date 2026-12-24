//! Réponse à un appel d'outil : politique, validation, confirmation, exécution et audit
//! (ADR-0009).

use std::ops::ControlFlow;

use anthropic::types::beta::messages::{BetaToolResultBlockParam, BetaToolUseBlock};
use nexus_core::{Capability, Decision};
use nexus_storage::{ActionOutcome, UserResponse};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::call_audit::CallAudit;
use super::outside_call::{TurnLink, unrecorded};
use super::routine::{CLOSED, CLOSED_MESSAGE};
use super::series::Stop;
use super::turn::TurnState;
use crate::confirmation::{ConfirmationAnswer, ConfirmationRequest};
use crate::error::AgentError;
use crate::events::{TurnEvent, emit};
use crate::tools::{PreparedCall, Tool, ToolError};

const UNKNOWN_TOOL: &str = "Cet outil n'existe pas. Utilise seulement les outils proposés.";

const PER_TURN_LIMIT: &str = "Limite atteinte pour cet outil dans ce message : cet appel n'a \
pas été exécuté. Ne le relance pas avant le prochain message de l'utilisateur.";

const REJECTED: &str =
    "L'utilisateur a refusé cette action ; ne la relance pas sans nouvelle demande.";

/// Réponse à un appel d'outil.
pub(super) enum CallAnswer {
    /// Résultat à renvoyer à Claude.
    Answered(BetaToolResultBlockParam),
    /// L'arrêt d'urgence a interrompu l'attente de la confirmation : l'appel reste à consigner.
    Cancelled,
    /// L'appel est déjà consigné, mais la série s'arrête après lui : arrêt d'urgence juste
    /// après l'approbation, ou erreur système pendant l'exécution.
    Halted {
        result: BetaToolResultBlockParam,
        stop: Stop,
    },
}

/// Résultat d'erreur d'un appel refusé par la politique : il nomme la capacité et dit comment
/// l'activer, pour que Claude n'essaie pas de la contourner.
fn denied_message(capability: Capability) -> String {
    format!(
        "Action refusée : la capacité « {capability:?} » n'est pas activée pour ce profil. Ne \
         cherche pas à la contourner ; l'utilisateur peut l'activer dans les réglages."
    )
}

/// Suites d'une exécution réussie de `tool` : prudence après un contenu extérieur, rappels à relire.
fn follow_execution(tool: &dyn Tool, state: &mut TurnState, events: &UnboundedSender<TurnEvent>) {
    if let Some(source) = tool.outside_source() {
        state.record_outside_content(source);
    }
    if tool.touches_alarms() {
        emit(events, TurnEvent::AlarmsChanged);
    }
}

impl Agent {
    /// Décide, confirme si besoin, exécute et consigne l'appel `call`.
    pub(super) async fn answer_call(
        &self,
        call: &BetaToolUseBlock,
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<CallAnswer, AgentError> {
        let Some(tool) = self.tools.get(&call.name) else {
            // Le nom vient du modèle : il n'est ni journalisé ni consigné.
            tracing::warn!("appel d'un outil inconnu");
            return Ok(CallAnswer::Answered(call.error_result(UNKNOWN_TOOL)));
        };
        let audit = CallAudit::for_tool(tool, &state.guarded(self.settings()));
        if audit.decision == Decision::Deny {
            let message = refusal(audit.capability, state);
            return self.not_run(&audit, None, call, &message).await;
        }
        let limited = tool
            .per_turn_limit()
            .is_some_and(|limit| state.executed(audit.tool) >= limit);
        if limited || state.is_closed(audit.tool) {
            return self.not_run(&audit, None, call, PER_TURN_LIMIT).await;
        }
        let mut prepared = match tool.prepare(&call.input) {
            Ok(prepared) => prepared,
            Err(error) => {
                let message = error.message_for_model();
                return self.not_run(&audit, None, call, &message).await;
            }
        };
        let link = state.link(events, cancel);
        let mut user_response = None;
        if audit.decision == Decision::Confirm {
            let asked = self.confirm_call(&audit, call, prepared.as_mut(), link);
            match asked.await? {
                ControlFlow::Break(answer) => return Ok(answer),
                ControlFlow::Continue(response) => user_response = Some(response),
            }
        }
        // L'arrêt d'urgence a pu suivre de près l'approbation : il l'emporte.
        if cancel.is_cancelled() {
            return self.cancelled_call(&audit, user_response, call).await;
        }
        emit(events, TurnEvent::ToolCall(audit.tool));
        let executed_before = state.executed(tool.name());
        let answer = self
            .execute_call(audit, user_response, call, prepared, state, link)
            .await?;
        if state.executed(tool.name()) > executed_before {
            follow_execution(tool, state, events);
        } else if tool.sends_out() {
            // Un envoi sans résultat a pu être facturé : il compte dans la limite.
            state.record_execution(tool.name());
        }
        Ok(answer)
    }

    /// Demande à l'utilisateur s'il autorise l'appel ; l'arrêt d'urgence annule l'attente. La
    /// question a pu durer : une capacité retirée entre-temps l'emporte sur l'approbation.
    async fn confirm_call(
        &self,
        audit: &CallAudit,
        call: &BetaToolUseBlock,
        prepared: &mut dyn PreparedCall,
        link: TurnLink<'_>,
    ) -> Result<ControlFlow<CallAnswer, UserResponse>, AgentError> {
        let context = self.tool_context(link);
        let text = match prepared.summary(&context).await {
            Ok(text) => text,
            Err(error) => {
                let message = error.message_for_model();
                let answer = self.not_run(audit, None, call, &message).await?;
                return Ok(ControlFlow::Break(answer));
            }
        };
        let request = ConfirmationRequest {
            tool: audit.tool,
            capability: audit.capability,
            risk: audit.risk,
            text,
        };
        let answer = tokio::select! {
            biased;
            () = link.cancel.cancelled() => None,
            answer = self.confirmer.confirm(&request) => Some(answer),
        };
        match answer {
            Some(ConfirmationAnswer::Approved) => {
                let response = Some(UserResponse::Approved);
                if self.capability_withdrawn(audit) {
                    let message = denied_message(audit.capability);
                    let answer = self.not_run(audit, response, call, &message).await?;
                    return Ok(ControlFlow::Break(answer));
                }
                Ok(ControlFlow::Continue(UserResponse::Approved))
            }
            Some(ConfirmationAnswer::Rejected) => {
                let response = Some(UserResponse::Rejected);
                let answer = self.not_run(audit, response, call, REJECTED).await?;
                Ok(ControlFlow::Break(answer))
            }
            // La série consigne l'annulation, avec les appels restants.
            None => Ok(ControlFlow::Break(CallAnswer::Cancelled)),
        }
    }

    /// Appel arrêté avant son exécution. Une approbation déjà donnée est consignée ici, avec
    /// l'annulation ; sans elle, la série consigne l'appel avec les autres appels restants.
    pub(super) async fn cancelled_call(
        &self,
        audit: &CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
    ) -> Result<CallAnswer, AgentError> {
        if user_response.is_none() {
            return Ok(CallAnswer::Cancelled);
        }
        let entry = audit.entry(&call.id, user_response, ActionOutcome::Cancelled);
        self.record_action(entry).await?;
        let result = call.error_result(Stop::Emergency.skip().message());
        Ok(CallAnswer::Halted {
            result,
            stop: Stop::Emergency,
        })
    }

    /// Vrai si les réglages, relus maintenant, refusent l'outil de `audit`.
    fn capability_withdrawn(&self, audit: &CallAudit) -> bool {
        !self.settings().capabilities.contains(audit.capability)
    }

    /// Agit d'abord hors de la base si l'appel le demande, puis exécute l'appel et consigne son
    /// issue dans la même transaction : une action réussie laisse toujours une entrée d'audit.
    async fn execute_call(
        &self,
        audit: CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        mut prepared: Box<dyn PreparedCall>,
        state: &mut TurnState,
        link: TurnLink<'_>,
    ) -> Result<CallAnswer, AgentError> {
        let call_audit = (&audit, user_response);
        let gathered = self.gather(call_audit, call, prepared.as_mut(), link);
        if let ControlFlow::Break(answer) = gathered.await? {
            return Ok(answer);
        }
        // Lire a pu durer : une capacité retirée entre-temps l'emporte.
        if self.capability_withdrawn(&audit) {
            let message = denied_message(audit.capability);
            return self.unfinished(&audit, user_response, call, &message).await;
        }
        let effect = self.act_outside(call_audit, call, prepared.as_ref(), state, link.cancel);
        let acted = match effect.await? {
            ControlFlow::Break(answer) => return Ok(answer),
            ControlFlow::Continue(acted) => acted,
        };
        let now = self.clock.now();
        let call_id = call.id.clone();
        let executed = self
            .store
            .run(move |store| {
                store.run_audited(
                    now,
                    |outcome| audit.entry(&call_id, user_response, outcome),
                    |store| prepared.execute(store, now),
                )
            })
            .await;
        match executed {
            // Déjà compté comme tentative.
            Ok(Ok(text)) if acted => Ok(CallAnswer::Answered(call.result(text))),
            // L'effet a eu lieu : il ne se consigne ni « échoué », ni « non exécuté ».
            Err(error) if acted => Ok(unrecorded(call, error)),
            executed => {
                self.settle_execution(audit, user_response, call, executed, state)
                    .await
            }
        }
    }

    /// Rend le résultat de l'appel. Sur une erreur de stockage pendant l'exécution, la
    /// transaction est en général annulée avec son entrée d'audit : l'échec est consigné à part,
    /// sans quoi la réparation du tour suivant noterait l'appel « non exécuté ».
    pub(super) async fn settle_execution(
        &self,
        audit: CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        executed: Result<Result<String, ToolError>, AgentError>,
        state: &mut TurnState,
    ) -> Result<CallAnswer, AgentError> {
        let result = match executed {
            Ok(Ok(text)) => {
                state.record_execution(audit.tool);
                call.result(text)
            }
            Ok(Err(error)) => {
                tracing::warn!(tool = audit.tool, %error, "échec d'un outil");
                call.error_result(error.message_for_model())
            }
            Err(error) => {
                let entry = audit.entry(&call.id, user_response, ActionOutcome::Failed);
                if let Err(audit_error) = self.record_action(entry).await {
                    tracing::warn!(tool = audit.tool, %audit_error, "échec non consigné");
                }
                let stop = Stop::System(error);
                let result = call.error_result(stop.skip().message());
                return Ok(CallAnswer::Halted { result, stop });
            }
        };
        Ok(CallAnswer::Answered(result))
    }

    /// Consigne un appel non exécuté et rend le résultat d'erreur `message`.
    pub(super) async fn not_run(
        &self,
        audit: &CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        message: &str,
    ) -> Result<CallAnswer, AgentError> {
        let entry = audit.entry(&call.id, user_response, ActionOutcome::NotRun);
        self.record_action(entry).await?;
        Ok(CallAnswer::Answered(call.error_result(message)))
    }

    pub(super) async fn record_action(
        &self,
        entry: nexus_storage::AuditEntry,
    ) -> Result<(), AgentError> {
        let now = self.clock.now();
        self.store
            .run(move |store| store.record_action(&entry, now))
            .await
    }
}

/// Refus d'une capacité absente : une routine n'en dispose pas même si le profil l'a permise.
fn refusal(capability: Capability, state: &TurnState) -> String {
    if state.routine_cap().is_some() && CLOSED.contains(&capability) {
        CLOSED_MESSAGE.to_owned()
    } else {
        denied_message(capability)
    }
}
