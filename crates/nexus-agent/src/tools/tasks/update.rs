//! Modifier le titre ou l'échéance d'une tâche.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, TaskDraft, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, checked_draft, draft_properties, draft_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct UpdateTask;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
    title: String,
    due: String,
}

struct Updating {
    id: TaskId,
    draft: TaskDraft,
    /// Tâche montrée à l'utilisateur ; la modification n'a lieu que si elle est inchangée.
    shown: Option<TaskDraft>,
}

impl Tool for UpdateTask {
    fn name(&self) -> &'static str {
        "update_task"
    }

    fn description(&self) -> &'static str {
        "Remplace le titre et l'échéance d'une tâche. L'identifiant vient de la liste des \
         tâches. Les deux champs remplacent les anciens : pour garder l'échéance, redonne-la."
    }

    fn input_schema(&self) -> Value {
        let mut properties = draft_properties();
        properties["id"] = json!({ "type": "integer", "description": "Identifiant de la tâche." });
        json!({
            "type": "object",
            "properties": properties,
            "required": ["id", "title", "due"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Sensitive
    }

    fn capability(&self) -> Capability {
        Capability::Organization
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Updating {
            id: TaskId::from_raw(input.id),
            draft: checked_draft(&input.title, &input.due)?,
            shown: None,
        }))
    }
}

impl PreparedCall for Updating {
    /// Relit la tâche pour montrer à l'utilisateur ce qui sera remplacé.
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
                action: "tools.tasks.update",
                detail: draft_text(&self.draft),
                place: None,
                replaced: Some(draft_text(&task.draft)),
            };
            self.shown = Some(task.draft);
            Ok(text)
        })
    }

    /// Sans résumé, rien n'a été montré : la modification est refusée plutôt que faite à
    /// l'aveugle.
    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        now: Timestamp,
    ) -> Result<String, ToolError> {
        let shown = self.shown.as_ref().ok_or(ToolError::Changed)?;
        store
            .update_task_if_unchanged(self.id, shown, &self.draft, now)
            .map_err(storage_error)?;
        Ok("Tâche modifiée.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::tasks::tests::{added, renamed};

    fn prepared(id: TaskId) -> Box<dyn PreparedCall> {
        UpdateTask
            .prepare(&json!({ "id": id.as_i64(), "title": "grand sapin", "due": "" }))
            .expect("entrée valide")
    }

    #[tokio::test]
    async fn should_show_old_task_when_summarized() {
        // Arrange
        let (context, store) = context();
        let mut call = prepared(added(&store, "sapin"));

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(
            summary.replaced.as_deref(),
            Some("Échéance : 24/12/2026 — sapin")
        );
    }

    #[tokio::test]
    async fn should_update_task_when_executed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = added(&store, "sapin");
        let mut call = prepared(id);
        call.summary(&context).await.expect("résumé");

        // Act
        executed(call, &store).expect("tâche modifiée");

        // Assert
        let task = store.lock().expect("verrou libre").task(id).expect("lue");
        assert_eq!(task.draft.title, "grand sapin");
    }

    #[test]
    fn should_refuse_update_when_nothing_was_shown() {
        // Arrange
        let (_context, store) = context();
        let call = prepared(added(&store, "sapin"));

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[tokio::test]
    async fn should_refuse_update_when_task_changed_after_summary() {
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
