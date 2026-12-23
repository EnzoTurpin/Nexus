//! Ce que la politique décide d'un outil pour un tour, et l'entrée d'audit qui en découle.

use nexus_core::{Capability, Decision, RiskLevel, decide};
use nexus_storage::{ActionOutcome, AuditEntry, OutsideContent, UserResponse};

use crate::settings::TurnSettings;
use crate::tools::Tool;

/// Longueur maximale d'un identifiant d'appel dans le journal d'audit (schéma v1).
const MAX_CALL_ID_CHARS: usize = 128;

/// Identifiant d'appel à consigner. L'identifiant vient de la réponse de l'API : hors des bornes
/// du schéma, il n'est pas consigné, sinon l'entrée serait refusée à chaque tentative et le
/// profil resterait bloqué.
fn storable_call_id(call_id: &str) -> Option<String> {
    let length = call_id.chars().count();
    (1..=MAX_CALL_ID_CHARS)
        .contains(&length)
        .then(|| call_id.to_owned())
}

/// Règles d'un appel : les réglages du profil, resserrés par ce que la conversation a lu.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rules {
    pub(super) settings: TurnSettings,
    /// Contenus extérieurs lus : certains outils demandent alors un accord.
    pub(super) read: OutsideContent,
}

/// Décision de la politique pour un outil, avec ce que le journal d'audit en retient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CallAudit {
    pub(super) tool: &'static str,
    pub(super) capability: Capability,
    pub(super) risk: RiskLevel,
    pub(super) decision: Decision,
    /// L'appel envoie quelque chose à l'extérieur dès sa lecture.
    pub(super) sends_out: bool,
}

impl CallAudit {
    /// Décision pour `tool` selon `rules`.
    pub(super) fn for_tool(tool: &dyn Tool, rules: &Rules) -> Self {
        let settings = &rules.settings;
        let decision = match decide(
            tool.risk(),
            tool.capability(),
            settings.autonomy,
            settings.capabilities,
        ) {
            Decision::Allow if tool.confirms_after(rules.read) => Decision::Confirm,
            decision => decision,
        };
        Self {
            tool: tool.name(),
            capability: tool.capability(),
            risk: tool.risk(),
            decision,
            sends_out: tool.sends_out(),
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
            call_id: storable_call_id(call_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_call_id_when_within_schema_bounds() {
        // Arrange
        let call_id = "toolu_01";

        // Act
        let stored = storable_call_id(call_id);

        // Assert
        assert_eq!(stored.as_deref(), Some("toolu_01"));
    }

    #[test]
    fn should_drop_call_id_when_longer_than_schema_allows() {
        // Arrange
        let call_id = "t".repeat(MAX_CALL_ID_CHARS + 1);

        // Act
        let stored = storable_call_id(&call_id);

        // Assert
        assert_eq!(stored, None);
    }

    #[test]
    fn should_drop_call_id_when_empty() {
        // Arrange
        let call_id = "";

        // Act
        let stored = storable_call_id(call_id);

        // Assert
        assert_eq!(stored, None);
    }
}
