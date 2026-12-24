//! Événements d'un tour envoyés à l'interface, dans l'ordre, par le canal de l'appel.

use nexus_agent::{PlanStep, RestartReason, StepStatus, TurnEvent};
use serde::Serialize;

use super::display_text;

/// Événement d'un tour. Il cite le texte de la réponse et des données personnelles : il
/// n'implémente pas `Debug` et n'est jamais journalisé.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TurnEventDto {
    /// Le message de l'utilisateur est enregistré.
    MessageStored,
    TextDelta {
        text: String,
    },
    BudgetAlert,
    ToolCall {
        tool: &'static str,
    },
    ConfirmationRequested {
        id: u32,
        tool: &'static str,
        capability: &'static str,
        risk: &'static str,
        /// Clé i18n de l'action.
        action: &'static str,
        detail: String,
        /// Où l'action a lieu, affiché à part du détail.
        #[serde(skip_serializing_if = "Option::is_none")]
        place: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        replaced: Option<String>,
        expires_in_seconds: u64,
    },
    ConfirmationClosed {
        id: u32,
        reason: ClosedReason,
    },
    /// Geste fait dans une application.
    Acting {
        application: String,
        gesture: &'static str,
    },
    /// Plan de la demande, complet à chaque fois.
    Plan {
        steps: Vec<PlanStepDto>,
    },
    Compacting,
    ConversationRestarted {
        reason: RestartReasonDto,
    },
}

/// Étape du plan.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct PlanStepDto {
    pub text: String,
    pub status: &'static str,
}

impl From<PlanStep> for PlanStepDto {
    fn from(step: PlanStep) -> Self {
        Self {
            text: display_text(&step.text),
            status: match step.status {
                StepStatus::Todo => "todo",
                StepStatus::Doing => "doing",
                StepStatus::Done => "done",
                StepStatus::Dropped => "dropped",
            },
        }
    }
}

/// Raison de la fermeture d'une demande de confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ClosedReason {
    Answered,
    Expired,
    Cancelled,
}

/// Raison d'un redémarrage de conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RestartReasonDto {
    CompactionFailed,
    HistoryUnreadable,
}

impl TurnEventDto {
    /// Événement à transmettre à l'interface, `None` pour un signal interne à la session.
    pub(crate) fn from_agent(event: TurnEvent) -> Option<Self> {
        Some(match event {
            TurnEvent::MessageStored => Self::MessageStored,
            TurnEvent::TextDelta(text) => Self::TextDelta { text },
            TurnEvent::BudgetAlert => Self::BudgetAlert,
            TurnEvent::ToolCall(tool) => Self::ToolCall { tool },
            TurnEvent::Acting {
                application,
                gesture,
            } => Self::Acting {
                application: display_text(&application),
                gesture,
            },
            TurnEvent::Plan(steps) => Self::Plan {
                steps: steps.into_iter().map(Into::into).collect(),
            },
            TurnEvent::Compacting => Self::Compacting,
            TurnEvent::ConversationRestarted(reason) => Self::ConversationRestarted {
                reason: match reason {
                    RestartReason::CompactionFailed => RestartReasonDto::CompactionFailed,
                    RestartReason::HistoryUnreadable => RestartReasonDto::HistoryUnreadable,
                },
            },
            TurnEvent::AlarmsChanged => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn json_of(event: TurnEventDto) -> serde_json::Value {
        serde_json::to_value(event).expect("événement sérialisé")
    }

    #[test]
    fn should_keep_alarm_signal_inside_session_when_converted() {
        // Act
        let event = TurnEventDto::from_agent(TurnEvent::AlarmsChanged);

        // Assert
        assert!(event.is_none());
    }

    #[test]
    fn should_send_every_step_when_plan_changes() {
        // Arrange
        let step = PlanStep {
            text: "Lire les notes".to_owned(),
            status: StepStatus::Doing,
        };
        let event =
            TurnEventDto::from_agent(TurnEvent::Plan(vec![step])).expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        let steps = json!([{ "text": "Lire les notes", "status": "doing" }]);
        assert_eq!(sent, json!({ "kind": "plan", "steps": steps }));
    }

    #[test]
    fn should_send_only_kind_when_message_stored() {
        // Arrange
        let event = TurnEventDto::from_agent(TurnEvent::MessageStored).expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(sent, json!({ "kind": "messageStored" }));
    }

    #[test]
    fn should_tag_text_with_kind_when_text_delta_sent() {
        // Arrange
        let event = TurnEventDto::from_agent(TurnEvent::TextDelta("Bonjour".to_owned()))
            .expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(sent, json!({ "kind": "textDelta", "text": "Bonjour" }));
    }

    #[test]
    fn should_name_reason_when_conversation_restarted() {
        // Arrange
        let event = TurnEventDto::from_agent(TurnEvent::ConversationRestarted(
            RestartReason::HistoryUnreadable,
        ))
        .expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(
            sent,
            json!({ "kind": "conversationRestarted", "reason": "historyUnreadable" })
        );
    }

    #[test]
    fn should_say_where_when_acting_in_an_application() {
        // Arrange
        let event = TurnEventDto::from_agent(TurnEvent::Acting {
            application: "Bloc-notes".to_owned(),
            gesture: "click",
        })
        .expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(
            sent,
            json!({ "kind": "acting", "application": "Bloc-notes", "gesture": "click" })
        );
    }

    #[test]
    fn should_name_tool_when_tool_called() {
        // Arrange
        let event =
            TurnEventDto::from_agent(TurnEvent::ToolCall("remember")).expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(sent, json!({ "kind": "toolCall", "tool": "remember" }));
    }

    #[test]
    fn should_send_kind_only_when_budget_alert() {
        // Arrange
        let event = TurnEventDto::from_agent(TurnEvent::BudgetAlert).expect("événement transmis");

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(sent, json!({ "kind": "budgetAlert" }));
    }

    #[test]
    fn should_omit_replaced_when_confirmation_replaces_nothing() {
        // Arrange
        let event = TurnEventDto::ConfirmationRequested {
            id: 1,
            tool: "remember",
            capability: "memory",
            risk: "reversible",
            action: "tools.memory.remember",
            detail: "Maman aime le thé".to_owned(),
            place: None,
            replaced: None,
            expires_in_seconds: 120,
        };

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(sent.get("replaced"), None);
    }

    #[test]
    fn should_use_camel_case_fields_when_confirmation_requested() {
        // Arrange
        let event = TurnEventDto::ConfirmationRequested {
            id: 3,
            tool: "update_memory",
            capability: "memory",
            risk: "sensitive",
            action: "tools.memory.update",
            detail: "Le dentiste est jeudi".to_owned(),
            place: None,
            replaced: Some("Le dentiste est mardi".to_owned()),
            expires_in_seconds: 120,
        };

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(
            sent,
            json!({
                "kind": "confirmationRequested", "id": 3, "tool": "update_memory",
                "capability": "memory", "risk": "sensitive", "action": "tools.memory.update",
                "detail": "Le dentiste est jeudi", "replaced": "Le dentiste est mardi",
                "expiresInSeconds": 120
            })
        );
    }

    #[test]
    fn should_name_reason_when_confirmation_closed() {
        // Arrange
        let event = TurnEventDto::ConfirmationClosed {
            id: 3,
            reason: ClosedReason::Expired,
        };

        // Act
        let sent = json_of(event);

        // Assert
        assert_eq!(
            sent,
            json!({ "kind": "confirmationClosed", "id": 3, "reason": "expired" })
        );
    }
}
