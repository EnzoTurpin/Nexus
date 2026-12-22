//! Appels d'outil que NEXUS n'exécute pas : chacun reçoit un résultat d'erreur, et chaque appel
//! d'un outil connu est consigné dans le journal d'audit (ADR-0009).

use anthropic::types::beta::messages::{BetaToolResultBlockParam, BetaToolUseBlock};
use nexus_core::Decision;
use nexus_storage::{ActionOutcome, AuditEntry, ConversationId};

use super::Agent;
use super::call_audit::CallAudit;
use super::turn::TurnState;
use crate::error::AgentError;
use crate::history::{encode, tool_results_message};
use crate::settings::TurnSettings;

/// Raison pour laquelle des appels ne sont pas exécutés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Skip {
    /// Le tour a atteint son nombre maximal de séries d'appels.
    ToolLimit,
    /// La réponse a été coupée par sa longueur maximale.
    Truncated,
    /// La réponse s'est arrêtée pour une raison inattendue.
    UnexpectedStop,
    /// L'utilisateur a déclenché l'arrêt d'urgence.
    EmergencyStop,
    /// Une erreur système a interrompu la série d'appels.
    SystemError,
    /// La réponse contient plus d'appels que NEXUS n'en exécute à la fois.
    TooManyCalls,
}

impl Skip {
    pub(super) const fn message(self) -> &'static str {
        match self {
            Self::ToolLimit => {
                "Limite d'appels d'outil atteinte pour ce message : cet appel n'a pas été \
                 exécuté. Réponds avec ce que tu sais déjà."
            }
            Self::Truncated => {
                "Réponse coupée par sa longueur maximale : cet appel n'a pas été exécuté."
            }
            Self::UnexpectedStop => {
                "Réponse arrêtée de façon inattendue : cet appel n'a pas été exécuté."
            }
            Self::EmergencyStop => "Arrêt d'urgence : cet appel n'a pas été exécuté.",
            Self::SystemError => "Erreur interne de NEXUS : cet appel n'a pas été exécuté.",
            Self::TooManyCalls => {
                "Trop d'appels d'outil dans une même réponse : cet appel n'a pas été exécuté. \
                 Fais moins d'appels à la fois."
            }
        }
    }

    /// Issue consignée : un appel arrêté par l'utilisateur est annulé, sauf si la politique
    /// l'aurait de toute façon refusé.
    const fn outcome(self, decision: Decision) -> ActionOutcome {
        match (self, decision) {
            (Self::EmergencyStop, Decision::Allow | Decision::Confirm) => ActionOutcome::Cancelled,
            _ => ActionOutcome::NotRun,
        }
    }
}

/// Résultats à renvoyer à Claude et entrées d'audit qui restent à écrire.
#[derive(Default)]
pub(super) struct Answers {
    pub(super) results: Vec<BetaToolResultBlockParam>,
    pub(super) entries: Vec<AuditEntry>,
    /// Un contenu extérieur a été lu : la conversation est marquée avant de recevoir les résultats.
    pub(super) outside_content: bool,
}

impl Answers {
    pub(super) fn extend(&mut self, other: Self) {
        self.results.extend(other.results);
        self.entries.extend(other.entries);
        self.outside_content |= other.outside_content;
    }
}

impl Agent {
    /// Résultats d'erreur et entrées d'audit pour `calls`, non exécutés pour la raison `skip`.
    /// Un outil inconnu n'est pas consigné : son nom vient du modèle. Les décisions viennent
    /// toutes de `settings`, lus une fois pour l'ensemble.
    pub(super) fn unexecuted(
        &self,
        calls: &[BetaToolUseBlock],
        skip: Skip,
        settings: &TurnSettings,
    ) -> Answers {
        let mut answers = Answers::default();
        for call in calls {
            answers.results.push(call.error_result(skip.message()));
            if let Some(tool) = self.tools.get(&call.name) {
                let audit = CallAudit::for_tool(tool, settings);
                let outcome = skip.outcome(audit.decision);
                answers.entries.push(audit.entry(&call.id, None, outcome));
            }
        }
        answers
    }

    /// Consigne les entrées puis enregistre les résultats, en un seul accès au stockage.
    pub(super) async fn write_answers(
        &self,
        conversation: ConversationId,
        answers: Answers,
    ) -> Result<(), AgentError> {
        if answers.results.is_empty() {
            return Ok(());
        }
        let message = encode(&tool_results_message(answers.results))?;
        let (entries, outside_content) = (answers.entries, answers.outside_content);
        let now = self.clock.now();
        self.store
            .run(move |store| {
                // En premier : un texte extérieur n'entre jamais dans une conversation sans marque.
                if outside_content {
                    store.mark_outside_content(conversation, now)?;
                }
                for entry in &entries {
                    store.record_action(entry, now)?;
                }
                store.append_message(conversation, &message, now)?;
                Ok::<_, AgentError>(())
            })
            .await
    }

    /// Répond à `calls` sans les exécuter, et les consigne.
    pub(super) async fn answer_unexecuted(
        &self,
        conversation: ConversationId,
        calls: &[BetaToolUseBlock],
        skip: Skip,
        state: &TurnState,
    ) -> Result<(), AgentError> {
        let answers = self.unexecuted(calls, skip, &state.guarded(self.settings()));
        self.write_answers(conversation, answers).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cancel_allowed_call_when_emergency_stop() {
        // Arrange
        let skip = Skip::EmergencyStop;

        // Act
        let outcome = skip.outcome(Decision::Allow);

        // Assert
        assert_eq!(outcome, ActionOutcome::Cancelled);
    }

    #[test]
    fn should_mark_denied_call_not_run_when_emergency_stop() {
        // Arrange
        let skip = Skip::EmergencyStop;

        // Act
        let outcome = skip.outcome(Decision::Deny);

        // Assert
        assert_eq!(outcome, ActionOutcome::NotRun);
    }

    #[test]
    fn should_mark_call_not_run_when_tool_limit_reached() {
        // Arrange
        let skip = Skip::ToolLimit;

        // Act
        let outcome = skip.outcome(Decision::Confirm);

        // Assert
        assert_eq!(outcome, ActionOutcome::NotRun);
    }
}
