//! Supprimer une note.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{NoteId, ProfileStore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct DeleteNote;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
}

struct Deleting {
    id: NoteId,
    /// Texte montré à l'utilisateur ; la suppression n'a lieu que s'il est inchangé.
    shown: Option<String>,
}

impl Tool for DeleteNote {
    fn name(&self) -> &'static str {
        "delete_note"
    }

    fn description(&self) -> &'static str {
        "Supprime définitivement une note, à la demande explicite du profil. L'identifiant vient \
         d'une lecture des notes."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant de la note." }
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
            id: NoteId::from_raw(input.id),
            shown: None,
        }))
    }
}

impl PreparedCall for Deleting {
    /// Relit la note pour montrer à l'utilisateur ce qui sera supprimé.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let note = context
                .store
                .run(move |store| store.note(id))
                .await
                .map_err(agent_error)?;
            let text = ConfirmationText {
                action: "tools.notes.delete",
                detail: note.body.clone(),
                place: None,
                replaced: None,
            };
            self.shown = Some(note.body);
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
        let shown = self.shown.as_deref().ok_or(ToolError::Changed)?;
        store
            .delete_note_if_unchanged(self.id, shown)
            .map_err(storage_error)?;
        Ok("Note supprimée.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::notes::tests::written;

    #[tokio::test]
    async fn should_show_note_when_summarized() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "code du garage");
        let mut call = DeleteNote
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(
            (summary.action, summary.detail.as_str()),
            ("tools.notes.delete", "code du garage")
        );
    }

    #[tokio::test]
    async fn should_delete_note_when_executed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "pain");
        let mut call = DeleteNote
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");
        call.summary(&context).await.expect("résumé");

        // Act
        executed(call, &store).expect("note supprimée");

        // Assert
        let found = store.lock().expect("verrou libre").note(id);
        assert!(matches!(
            found,
            Err(nexus_storage::StorageError::NoteNotFound)
        ));
    }

    #[tokio::test]
    async fn should_report_not_found_when_note_missing() {
        // Arrange
        let (context, _store) = context();
        let mut call = DeleteNote
            .prepare(&json!({ "id": 99 }))
            .expect("entrée valide");

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }

    #[tokio::test]
    async fn should_refuse_delete_when_note_changed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "pain");
        let mut call = DeleteNote
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");
        call.summary(&context).await.expect("résumé");
        store
            .lock()
            .expect("verrou libre")
            .update_note_if_unchanged(id, "pain", "beurre", crate::test_support::now())
            .expect("note changée entre-temps");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[test]
    fn should_refuse_delete_when_nothing_was_shown() {
        // Arrange
        let (_context, store) = context();
        let id = written(&store, "pain");
        let call = DeleteNote
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }
}
