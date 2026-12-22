//! Programmer un rappel.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, ReminderDraft};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{checked_draft, draft_text, ensure_ahead, paris_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct SetReminder;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    text: String,
    at: String,
}

struct Setting {
    draft: ReminderDraft,
}

/// Un texte lu par Claude pourrait lui faire programmer de nombreux rappels : trois par message
/// suffisent.
const MAX_SET_PER_TURN: usize = 3;

impl Tool for SetReminder {
    fn name(&self) -> &'static str {
        "set_reminder"
    }

    fn description(&self) -> &'static str {
        "Programme un rappel : une notification Windows à l'heure dite, même si le profil est \
         verrouillé (elle dit alors seulement « Rappel pour » et le nom du profil). L'heure est \
         celle de Paris, au format AAAA-MM-JJTHH:MM, dans les deux ans. Texte court, 200 \
         caractères au plus, sur une ligne. Trois rappels au plus par message."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "Ce qu'il faut rappeler." },
                "at": { "type": "string", "description": "Heure de Paris, AAAA-MM-JJTHH:MM." }
            },
            "required": ["text", "at"],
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
        Ok(Box::new(Setting {
            draft: checked_draft(&input.text, &input.at)?,
        }))
    }

    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_SET_PER_TURN)
    }
}

impl PreparedCall for Setting {
    /// Refuse dès ici un rappel passé ou trop lointain : l'utilisateur ne confirme pas pour rien.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            ensure_ahead(self.draft.due_at, context.now)?;
            Ok(ConfirmationText {
                action: "tools.reminders.set",
                detail: draft_text(&self.draft),
                place: None,
                replaced: None,
            })
        })
    }

    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        now: Timestamp,
    ) -> Result<String, ToolError> {
        ensure_ahead(self.draft.due_at, now)?;
        let id = store
            .add_reminder(&self.draft, now)
            .map_err(storage_error)?;
        Ok(format!(
            "Rappel programmé le {}, identifiant {}.",
            paris_text(self.draft.due_at),
            id.as_i64()
        ))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};

    #[test]
    fn should_store_reminder_when_executed() {
        // Arrange
        let (_context, store) = context();
        let call = SetReminder
            .prepare(&json!({ "text": "appeler Maman", "at": "2026-12-24T09:00" }))
            .expect("entrée valide");

        // Act
        executed(call, &store).expect("rappel programmé");

        // Assert
        let pending = store
            .lock()
            .expect("verrou libre")
            .pending_reminders(5)
            .expect("lus");
        assert_eq!(pending[0].draft.text, "appeler Maman");
    }

    #[test]
    fn should_refuse_reminder_when_time_already_past() {
        // Arrange
        let (_context, store) = context();
        let call = SetReminder
            .prepare(&json!({ "text": "trop tard", "at": "2020-01-01T09:00" }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }

    #[tokio::test]
    async fn should_refuse_before_confirmation_when_time_already_past() {
        // Arrange
        let (context, _store) = context();
        let mut call = SetReminder
            .prepare(&json!({ "text": "trop tard", "at": "2020-01-01T09:00" }))
            .expect("entrée valide");

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn should_refuse_reminder_when_hundred_already_pending() {
        // Arrange
        let (_context, store) = context();
        for _ in 0..nexus_storage::MAX_PENDING_REMINDERS {
            crate::tools::reminders::tests::scheduled(&store, "x");
        }
        let call = SetReminder
            .prepare(&json!({ "text": "un de trop", "at": "2026-12-24T09:00" }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(
            result,
            Err(ToolError::InvalidInput("100 rappels sont déjà en attente"))
        ));
    }

    #[test]
    fn should_limit_reminders_when_turn_counts_calls() {
        // Act
        let limit = SetReminder.per_turn_limit();

        // Assert
        assert_eq!(limit, Some(3));
    }
}
