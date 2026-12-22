//! Marquer une tâche faite, ou de nouveau à faire.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{ProfileStore, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, draft_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct SetTaskDone;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
    done: bool,
}

struct Marking {
    id: TaskId,
    done: bool,
}

impl Tool for SetTaskDone {
    fn name(&self) -> &'static str {
        "set_task_done"
    }

    fn description(&self) -> &'static str {
        "Marque une tâche faite (done: true), ou de nouveau à faire (done: false). \
         L'identifiant vient de la liste des tâches."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant de la tâche." },
                "done": { "type": "boolean", "description": "Vrai si la tâche est faite." }
            },
            "required": ["id", "done"],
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
        Ok(Box::new(Marking {
            id: TaskId::from_raw(input.id),
            done: input.done,
        }))
    }
}

impl PreparedCall for Marking {
    /// Relit la tâche pour montrer laquelle change d'état.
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
            Ok(ConfirmationText {
                action: if self.done {
                    "tools.tasks.complete"
                } else {
                    "tools.tasks.reopen"
                },
                detail: draft_text(&task.draft),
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
        store
            .set_task_done(self.id, self.done, now)
            .map_err(storage_error)?;
        Ok(if self.done {
            "Tâche marquée faite."
        } else {
            "Tâche de nouveau à faire."
        }
        .to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_support::now;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::tasks::tests::added;

    #[test]
    fn should_mark_task_done_when_executed() {
        // Arrange
        let (_context, store) = context();
        let id = added(&store, "sapin");
        let call = SetTaskDone
            .prepare(&json!({ "id": id.as_i64(), "done": true }))
            .expect("entrée valide");

        // Act
        executed(call, &store).expect("tâche faite");

        // Assert
        let task = store.lock().expect("verrou libre").task(id).expect("lue");
        assert_eq!(task.done_at, Some(now()));
    }

    #[test]
    fn should_reopen_task_when_executed_as_not_done() {
        // Arrange
        let (_context, store) = context();
        let id = added(&store, "sapin");
        store
            .lock()
            .expect("verrou libre")
            .set_task_done(id, true, now())
            .expect("faite");
        let call = SetTaskDone
            .prepare(&json!({ "id": id.as_i64(), "done": false }))
            .expect("entrée valide");

        // Act
        executed(call, &store).expect("tâche rouverte");

        // Assert
        let task = store.lock().expect("verrou libre").task(id).expect("lue");
        assert_eq!(task.done_at, None);
    }

    #[tokio::test]
    async fn should_name_reopening_when_summarized_as_not_done() {
        // Arrange
        let (context, store) = context();
        let id = added(&store, "sapin");
        let mut call = SetTaskDone
            .prepare(&json!({ "id": id.as_i64(), "done": false }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(summary.action, "tools.tasks.reopen");
    }

    #[tokio::test]
    async fn should_report_not_found_when_task_missing() {
        // Arrange
        let (context, _store) = context();
        let mut call = SetTaskDone
            .prepare(&json!({ "id": 42, "done": true }))
            .expect("entrée valide");

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }
}
