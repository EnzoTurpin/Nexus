//! Annuler un rappel en attente.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, ReminderDraft, ReminderId, ReminderState};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, draft_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct CancelReminder;

const NOT_PENDING: &str = "ce rappel a déjà sonné ou été annulé";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
}

struct Cancelling {
    id: ReminderId,
    /// Rappel montré à l'utilisateur ; l'annulation n'a lieu que s'il est inchangé.
    shown: Option<ReminderDraft>,
}

impl Tool for CancelReminder {
    fn name(&self) -> &'static str {
        "cancel_reminder"
    }

    fn description(&self) -> &'static str {
        "Annule un rappel en attente. L'identifiant vient de la liste des rappels. Pour changer \
         l'heure, annule puis programme un nouveau rappel."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant du rappel." }
            },
            "required": ["id"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Sensitive
    }

    fn capability(&self) -> Capability {
        Capability::Organization
    }

    fn touches_alarms(&self) -> bool {
        true
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Cancelling {
            id: ReminderId::from_raw(input.id),
            shown: None,
        }))
    }
}

impl PreparedCall for Cancelling {
    /// Relit le rappel pour montrer à l'utilisateur celui qui sera annulé.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let reminder = context
                .store
                .run(move |store| store.reminder(id))
                .await
                .map_err(agent_error)?;
            if reminder.state != ReminderState::Pending {
                return Err(ToolError::InvalidInput(NOT_PENDING));
            }
            let text = ConfirmationText {
                action: "tools.reminders.cancel",
                detail: draft_text(&reminder.draft),
                place: None,
                replaced: None,
            };
            self.shown = Some(reminder.draft);
            Ok(text)
        })
    }

    /// Sans résumé, rien n'a été montré : l'annulation est refusée plutôt que faite à l'aveugle.
    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        now: Timestamp,
    ) -> Result<String, ToolError> {
        let shown = self.shown.as_ref().ok_or(ToolError::Changed)?;
        store
            .cancel_reminder_if_unchanged(self.id, shown, now)
            .map_err(storage_error)?;
        Ok("Rappel annulé.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_support::now;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::reminders::tests::scheduled;

    fn prepared(id: ReminderId) -> Box<dyn PreparedCall> {
        CancelReminder
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide")
    }

    #[tokio::test]
    async fn should_cancel_reminder_when_executed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = scheduled(&store, "thé");
        let mut call = prepared(id);
        call.summary(&context).await.expect("résumé");

        // Act
        executed(call, &store).expect("rappel annulé");

        // Assert
        let reminder = store
            .lock()
            .expect("verrou libre")
            .reminder(id)
            .expect("lu");
        assert_eq!(reminder.state, ReminderState::Cancelled);
    }

    #[test]
    fn should_refuse_cancel_when_nothing_was_shown() {
        // Arrange
        let (_context, store) = context();
        let call = prepared(scheduled(&store, "thé"));

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[tokio::test]
    async fn should_refuse_cancel_when_reminder_rang_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = scheduled(&store, "thé");
        let mut call = prepared(id);
        call.summary(&context).await.expect("résumé");
        store
            .lock()
            .expect("verrou libre")
            .set_reminder_state(id, ReminderState::Notified, now())
            .expect("sonné");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[tokio::test]
    async fn should_refuse_before_confirmation_when_reminder_already_cancelled() {
        // Arrange
        let (context, store) = context();
        let id = scheduled(&store, "thé");
        store
            .lock()
            .expect("verrou libre")
            .set_reminder_state(id, ReminderState::Cancelled, now())
            .expect("annulé");
        let mut call = prepared(id);

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(NOT_PENDING))));
    }

    #[tokio::test]
    async fn should_report_not_found_when_reminder_missing() {
        // Arrange
        let (context, _store) = context();
        let mut call = prepared(ReminderId::from_raw(42));

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }
}
