//! Ajouter une tâche.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, TaskDraft};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{checked_draft, draft_properties, draft_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct AddTask;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    title: String,
    due: String,
}

struct Adding {
    draft: TaskDraft,
}

/// Un texte lu par Claude pourrait lui faire ajouter de nombreuses tâches : cinq par message
/// suffisent à dicter une petite liste.
const MAX_ADDED_PER_TURN: usize = 5;

impl Tool for AddTask {
    fn name(&self) -> &'static str {
        "add_task"
    }

    fn description(&self) -> &'static str {
        "Ajoute une tâche à faire au profil, avec une échéance (un jour, sans heure) s'il en \
         donne une. Une tâche n'envoie aucune notification : pour être prévenu à une heure \
         précise, il faut un rappel. Cinq tâches au plus par message."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": draft_properties(),
            "required": ["title", "due"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Reversible
    }

    fn capability(&self) -> Capability {
        Capability::Organization
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Adding {
            draft: checked_draft(&input.title, &input.due)?,
        }))
    }

    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_ADDED_PER_TURN)
    }
}

impl PreparedCall for Adding {
    fn summary<'a>(
        &'a mut self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            Ok(ConfirmationText {
                action: "tools.tasks.add",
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
        let id = store.add_task(&self.draft, now).map_err(storage_error)?;
        Ok(format!("Tâche ajoutée, identifiant {}.", id.as_i64()))
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use nexus_storage::TaskFilter;
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};

    #[test]
    fn should_store_task_when_executed() {
        // Arrange
        let (_context, store) = context();
        let call = AddTask
            .prepare(&json!({ "title": "acheter le sapin", "due": "2026-12-20" }))
            .expect("entrée valide");

        // Act
        executed(call, &store).expect("tâche ajoutée");

        // Assert
        let tasks = store
            .lock()
            .expect("verrou libre")
            .tasks(TaskFilter::Open, 5)
            .expect("lues");
        assert_eq!(tasks[0].draft.due, Some(date(2026, 12, 20)));
    }

    #[tokio::test]
    async fn should_show_title_and_due_date_when_summarized() {
        // Arrange
        let (context, _store) = context();
        let mut call = AddTask
            .prepare(&json!({ "title": "sapin", "due": "2026-12-20" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(summary.detail, "Échéance : 20/12/2026 — sapin");
    }

    #[test]
    fn should_limit_additions_when_turn_counts_calls() {
        // Act
        let limit = AddTask.per_turn_limit();

        // Assert
        assert_eq!(limit, Some(5));
    }
}
