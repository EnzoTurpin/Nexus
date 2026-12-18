//! Ce que la politique décide d'un outil pour un tour, et l'entrée d'audit qui en découle.

use nexus_core::{Capability, Decision, RiskLevel, decide};
use nexus_storage::{ActionOutcome, AuditEntry, UserResponse};

use crate::settings::TurnSettings;
use crate::tools::Tool;

/// Décision de la politique pour un outil, avec ce que le journal d'audit en retient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CallAudit {
    pub(super) tool: &'static str,
    pub(super) capability: Capability,
    pub(super) risk: RiskLevel,
    pub(super) decision: Decision,
}

impl CallAudit {
    /// Décision pour `tool` selon l'autonomie et les capacités consenties du profil.
    pub(super) fn for_tool(tool: &dyn Tool, settings: &TurnSettings) -> Self {
        Self {
            tool: tool.name(),
            capability: tool.capability(),
            risk: tool.risk(),
            decision: decide(
                tool.risk(),
                tool.capability(),
                settings.autonomy,
                settings.capabilities,
            ),
        }
    }

    /// Entrée d'audit de l'appel `call_id`.
    pub(super) fn entry(
        &self,
        call_id: &str,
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
            call_id: Some(call_id.to_owned()),
        }
    }
}
