//! Modifier une note existante.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{NoteId, ProfileStore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, checked_note, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct UpdateNote;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
    text: String,
}

struct Updating {
    id: NoteId,
    text: String,
    /// Texte montré à l'utilisateur ; la modification n'a lieu que s'il est inchangé.
    shown: Option<String>,
}

impl Tool for UpdateNote {
    fn name(&self) -> &'static str {
        "update_note"
    }

    fn description(&self) -> &'static str {
        "Remplace le texte d'une note. L'identifiant vient d'une lecture des notes. Le nouveau \
         texte remplace l'ancien en entier : pour ajouter un élément à une liste, reprends-la en \
         entier. 2 000 caractères au plus, sur une seule ligne."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant de la note." },
                "text": { "type": "string", "description": "Nouveau texte complet." }
            },
            "required": ["id", "text"],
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
            id: NoteId::from_raw(input.id),
            text: checked_note(&input.text)?,
            shown: None,
        }))
    }
}

impl PreparedCall for Updating {
    /// Relit la note pour montrer à l'utilisateur le texte qui sera remplacé.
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
                action: "tools.notes.update",
                detail: self.text.clone(),
                place: None,
                replaced: Some(note.body.clone()),
            };
            self.shown = Some(note.body);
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
        let shown = self.shown.as_deref().ok_or(ToolError::Changed)?;
        store
            .update_note_if_unchanged(self.id, shown, &self.text, now)
            .map_err(storage_error)?;
        Ok("Note modifiée.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};
    use crate::tools::notes::tests::written;

    #[tokio::test]
    async fn should_show_old_text_when_summarized() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "pain");
        let mut call = UpdateNote
            .prepare(&json!({ "id": id.as_i64(), "text": "pain, lait" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(summary.replaced.as_deref(), Some("pain"));
    }

    #[tokio::test]
    async fn should_replace_text_when_executed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "pain");
        let mut call = UpdateNote
            .prepare(&json!({ "id": id.as_i64(), "text": "pain, lait" }))
            .expect("entrée valide");
        call.summary(&context).await.expect("résumé");

        // Act
        executed(call, &store).expect("note modifiée");

        // Assert
        let note = store
            .lock()
            .expect("verrou libre")
            .note(id)
            .expect("note lue");
        assert_eq!(note.body, "pain, lait");
    }

    #[tokio::test]
    async fn should_refuse_update_when_note_changed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = written(&store, "pain");
        let mut call = UpdateNote
            .prepare(&json!({ "id": id.as_i64(), "text": "pain, lait" }))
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

    #[tokio::test]
    async fn should_report_not_found_when_note_missing() {
        // Arrange
        let (context, _store) = context();
        let mut call = UpdateNote
            .prepare(&json!({ "id": 99, "text": "pain" }))
            .expect("entrée valide");

        // Act
        let result = call.summary(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }

    #[test]
    fn should_refuse_update_when_nothing_was_shown() {
        // Arrange
        let (_context, store) = context();
        let id = written(&store, "pain");
        let call = UpdateNote
            .prepare(&json!({ "id": id.as_i64(), "text": "lait" }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }
}
