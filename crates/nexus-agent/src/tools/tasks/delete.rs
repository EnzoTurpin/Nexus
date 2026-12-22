//! Supprimer une tâche.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, TaskDraft, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, draft_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct DeleteTask;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
}

struct Deleting {
    id: TaskId,
    /// Tâche montrée à l'utilisateur ; la suppression n'a lieu que si elle est inchangée.
    shown: Option<TaskDraft>,
}

impl Tool for DeleteTask {
    fn name(&self) -> &'static str {
        "delete_task"
    }

    fn description(&self) -> &'static str {
        "Supprime définitivement une tâche. Pour une tâche terminée, préfère la marquer faite. \
         L'identifiant vient de la liste des tâches."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant de la tâche." }
            },
            "required": ["id"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Critical
    }

    fn capability(&self) -> Capability {
        Capability::Organization
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Deleting {
            id: TaskId::from_raw(input.id),
            shown: None,
        }))
    }
}

impl PreparedCall for Deleting {
    /// Relit la tâche pour montrer à l'utilisateur celle qui sera supprimée.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let task = context
                .store
                .run(move |store| store.task(id))
                .await
                .map_err(agent_error)?;
            let text = ConfirmationText {
                action: "tools.tasks.delete",
                detail: draft_text(&task.draft),
                place: None,
                replaced: None,
            };
            self.shown = Some(task.draft);
            Ok(text)
        })
    }

    /// Sans résumé, rien n'a été montré : la suppression est refusée plutôt que faite à
    /// l'aveugle.
    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        let shown = self.shown.as_ref().ok_or(ToolError::Changed)?;
        store
            .delete_task_if_unchanged(self.id, shown)
            .map_err(storage_error)?;
        Ok("Tâche supprimée.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use nexus_storage::StorageError;
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::tasks::tests::{added, renamed};

    fn prepared(id: TaskId) -> Box<dyn PreparedCall> {
        DeleteTask
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide")
    }

    #[tokio::test]
    async fn should_delete_task_when_executed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = added(&store, "sapin");
        let mut call = prepared(id);
        call.summary(&context).await.expect("résumé");

        // Act
        executed(call, &store).expect("tâche supprimée");

        // Assert
        let found = store.lock().expect("verrou libre").task(id);
        assert!(matches!(found, Err(StorageError::TaskNotFound)));
    }

    #[tokio::test]
    async fn should_refuse_delete_when_task_changed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = added(&store, "sapin");
        let mut call = prepared(id);
        call.summary(&context).await.expect("résumé");
        renamed(&store, id, "autre");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[test]
    fn should_refuse_delete_when_nothing_was_shown() {
        // Arrange
        let (_context, store) = context();
        let call = prepared(added(&store, "sapin"));

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[tokio::test]
    async fn should_report_not_found_when_task_missing() {
        // Arrange
        let (context, _store) = context();
        let mut call = prepared(TaskId::from_raw(42));

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }
}
