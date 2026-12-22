//! Écrire une nouvelle note.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::ProfileStore;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{checked_note, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct CreateNote;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    text: String,
}

struct Creating {
    text: String,
}

/// Un texte lu par Claude pourrait lui faire écrire de nombreuses notes : trois par message
/// suffisent à un usage normal.
const MAX_CREATED_PER_TURN: usize = 3;

impl Tool for CreateNote {
    fn name(&self) -> &'static str {
        "create_note"
    }

    fn description(&self) -> &'static str {
        "Écrit une note à la demande du profil : une liste, une idée, une information à garder \
         telle quelle. Une note tient en 2 000 caractères au plus, sur une seule ligne ; sépare \
         les éléments d'une liste par des virgules ou des points-virgules. Pour un fait durable \
         sur la famille, préfère un souvenir."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "Texte complet de la note." }
            },
            "required": ["text"],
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
        Ok(Box::new(Creating {
            text: checked_note(&input.text)?,
        }))
    }

    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_CREATED_PER_TURN)
    }
}

impl PreparedCall for Creating {
    fn summary<'a>(
        &'a mut self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            Ok(ConfirmationText {
                action: "tools.notes.create",
                detail: self.text.clone(),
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
        let id = store.create_note(&self.text, now).map_err(storage_error)?;
        Ok(format!("Note écrite, identifiant {}.", id.as_i64()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, executed};

    #[test]
    fn should_store_note_when_executed() {
        // Arrange
        let (_context, store) = context();
        let call = CreateNote
            .prepare(&json!({ "text": "pain, lait, œufs" }))
            .expect("entrée valide");

        // Act
        executed(call, &store).expect("note écrite");

        // Assert
        let recent = store
            .lock()
            .expect("verrou libre")
            .recent_notes(1)
            .expect("lues");
        assert_eq!(recent[0].body, "pain, lait, œufs");
    }

    #[test]
    fn should_give_note_id_when_executed() {
        // Arrange
        let (_context, store) = context();
        let call = CreateNote
            .prepare(&json!({ "text": "pain" }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert_eq!(result.expect("note écrite"), "Note écrite, identifiant 1.");
    }

    #[tokio::test]
    async fn should_describe_note_when_summarized() {
        // Arrange
        let (context, _store) = context();
        let mut call = CreateNote
            .prepare(&json!({ "text": "idée : un chat" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await.expect("résumé");

        // Assert
        assert_eq!(
            (summary.action, summary.detail.as_str()),
            ("tools.notes.create", "idée : un chat")
        );
    }

    #[test]
    fn should_reject_input_when_text_has_line_break() {
        // Arrange
        let input = json!({ "text": "pain\nlait" });

        // Act
        let result = CreateNote.prepare(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn should_limit_creations_when_turn_counts_calls() {
        // Arrange
        let tool = CreateNote;

        // Act
        let limit = tool.per_turn_limit();

        // Assert
        assert_eq!(limit, Some(3));
    }
}
