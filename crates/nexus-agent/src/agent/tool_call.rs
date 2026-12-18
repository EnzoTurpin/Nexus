//! Réponse à un appel d'outil : politique, validation, confirmation, exécution et audit
//! (ADR-0009). Tout appel d'un outil connu laisse une entrée dans le journal d'audit.

use std::ops::ControlFlow;

use anthropic::types::beta::messages::{BetaToolResultBlockParam, BetaToolUseBlock};
use nexus_core::{Capability, Decision, RiskLevel, decide};
use nexus_storage::{ActionOutcome, AuditEntry, UserResponse};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use crate::confirmation::{ConfirmationAnswer, ConfirmationRequest};
use crate::error::AgentError;
use crate::events::{TurnEvent, emit};
use crate::settings::TurnSettings;
use crate::tools::{PreparedCall, ToolContext};

const UNKNOWN_TOOL: &str = "Cet outil n'existe pas. Utilise seulement les outils proposés.";

const REJECTED: &str =
    "L'utilisateur a refusé cette action ; ne la relance pas sans nouvelle demande.";

/// Réponse à un appel d'outil.
pub(super) enum CallAnswer {
    /// Résultat à renvoyer à Claude.
    Answered(BetaToolResultBlockParam),
    /// L'arrêt d'urgence a interrompu l'attente de la confirmation.
    Cancelled,
}

/// Ce que le journal d'audit retient d'un appel, hors réponse de l'utilisateur et issue.
struct CallAudit {
    tool: &'static str,
    capability: Capability,
    risk: RiskLevel,
    decision: Decision,
}

impl CallAudit {
    fn entry(
        &self,
        user_response: Option<UserResponse>,
        outcome: ActionOutcome,
    ) -> AuditEntry {
        AuditEntry {
            tool: self.tool,
            capability: self.capability,
            risk: self.risk,
            decision: self.decision,
            user_response,
            outcome,
            call_id: None,
        }
    }
}

/// Résultat d'erreur d'un appel refusé par la politique : il nomme la capacité et dit comment
/// l'activer, pour que Claude n'essaie pas de la contourner.
fn denied_message(capability: Capability) -> String {
    format!(
        "Action refusée : la capacité « {capability:?} » n'est pas activée pour ce profil. Ne \
         cherche pas à la contourner ; l'utilisateur peut l'activer dans les réglages."
    )
}

impl Agent {
    /// Décide, confirme si besoin, exécute et consigne l'appel `call`.
    pub(super) async fn answer_call(
        &self,
        call: &BetaToolUseBlock,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<CallAnswer, AgentError> {
        let Some(tool) = self.tools.get(&call.name) else {
            // Le nom vient du modèle : il n'est ni journalisé ni consigné.
            tracing::warn!("appel d'un outil inconnu");
            return Ok(CallAnswer::Answered(call.error_result(UNKNOWN_TOOL)));
        };
        let audit = CallAudit {
            tool: tool.name(),
            capability: tool.capability(),
            risk: tool.risk(),
            decision: decide(
                tool.risk(),
                tool.capability(),
                settings.autonomy,
                settings.capabilities,
            ),
        };
        if audit.decision == Decision::Deny {
            return self
                .not_run(&audit, None, call, &denied_message(audit.capability))
                .await;
        }
        let prepared = match tool.prepare(&call.input) {
            Ok(prepared) => prepared,
            Err(error) => {
                return self
                    .not_run(&audit, None, call, &error.message_for_model())
                    .await;
            }
        };
        let context = ToolContext {
            store: self.store.clone(),
            now: self.clock.now(),
        };
        let user_response = if audit.decision == Decision::Confirm {
            let asked = self
                .confirm_call(&audit, call, prepared.as_ref(), &context, cancel)
                .await?;
            if let ControlFlow::Break(answer) = asked {
                return Ok(answer);
            }
            Some(UserResponse::Approved)
        } else {
            None
        };
        emit(events, TurnEvent::ToolCall(tool.name()));
        self.execute_call(&audit, user_response, call, prepared, &context)
            .await
    }

    /// Demande à l'utilisateur s'il autorise l'appel ; l'arrêt d'urgence annule l'attente.
    async fn confirm_call(
        &self,
        audit: &CallAudit,
        call: &BetaToolUseBlock,
        prepared: &dyn PreparedCall,
        context: &ToolContext,
        cancel: &CancellationToken,
    ) -> Result<ControlFlow<CallAnswer>, AgentError> {
        let summary = match prepared.summary(context).await {
            Ok(summary) => summary,
            Err(error) => {
                let answer = self
                    .not_run(audit, None, call, &error.message_for_model())
                    .await?;
                return Ok(ControlFlow::Break(answer));
            }
        };
        let request = ConfirmationRequest {
            tool: audit.tool,
            capability: audit.capability,
            risk: audit.risk,
            summary,
        };
        let answer = tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            answer = self.confirmer.confirm(&request) => Some(answer),
        };
        match answer {
            Some(ConfirmationAnswer::Approved) => Ok(ControlFlow::Continue(())),
            Some(ConfirmationAnswer::Rejected) => {
                let answer = self
                    .not_run(audit, Some(UserResponse::Rejected), call, REJECTED)
                    .await?;
                Ok(ControlFlow::Break(answer))
            }
            None => {
                self.record_action(audit.entry(None, ActionOutcome::NotRun))
                    .await?;
                Ok(ControlFlow::Break(CallAnswer::Cancelled))
            }
        }
    }

    async fn execute_call(
        &self,
        audit: &CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        prepared: Box<dyn PreparedCall>,
        context: &ToolContext,
    ) -> Result<CallAnswer, AgentError> {
        let (outcome, result) = match prepared.execute(context).await {
            Ok(text) => (ActionOutcome::Succeeded, call.result(text)),
            Err(error) => {
                tracing::warn!(tool = audit.tool, %error, "échec d'un outil");
                (
                    ActionOutcome::Failed,
                    call.error_result(error.message_for_model()),
                )
            }
        };
        self.record_action(audit.entry(user_response, outcome))
            .await?;
        Ok(CallAnswer::Answered(result))
    }

    /// Consigne un appel non exécuté et rend le résultat d'erreur `message`.
    async fn not_run(
        &self,
        audit: &CallAudit,
        user_response: Option<UserResponse>,
        call: &BetaToolUseBlock,
        message: &str,
    ) -> Result<CallAnswer, AgentError> {
        self.record_action(audit.entry(user_response, ActionOutcome::NotRun))
            .await?;
        Ok(CallAnswer::Answered(call.error_result(message)))
    }

    async fn record_action(&self, entry: AuditEntry) -> Result<(), AgentError> {
        let now = self.clock.now();
        self.store
            .run(move |store| store.record_action(&entry, now))
            .await
    }
}
