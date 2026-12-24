//! Retenir un nouveau souvenir.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{MemorySource, ProfileStore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MAX_MEMORY_CHARS, TOO_LONG_MEMORY, checked_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct Remember;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    content: String,
}

struct Remembering {
    content: String,
    source: MemorySource,
}

impl Tool for Remember {
    fn name(&self) -> &'static str {
        "remember"
    }

    fn description(&self) -> &'static str {
        "Retient un fait durable sur le profil ou sa famille, pour s'en servir dans les \
         conversations suivantes : une préférence, une date, une information utile. Un souvenir \
         tient en une phrase autonome de 1 000 caractères au plus, sur une seule ligne. Ne \
         retiens ni mot de passe ni code bancaire."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "content": {
                    "type": "string",
                    "description": "Le fait à retenir, en une phrase autonome."
                }
            },
            "required": ["content"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Reversible
    }

    fn capability(&self) -> Capability {
        Capability::Memory
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        let content = checked_text(&input.content, MAX_MEMORY_CHARS, TOO_LONG_MEMORY)?;
        Ok(Box::new(Remembering {
            content,
            source: MemorySource::default(),
        }))
    }

    /// Un texte lu par Claude pourrait lui faire retenir de nombreux faux souvenirs : trois par
    /// message suffisent à un usage normal.
    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_REMEMBERED_PER_TURN)
    }
}

const MAX_REMEMBERED_PER_TURN: usize = 3;

impl PreparedCall for Remembering {
    fn summary<'a>(
        &'a mut self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            Ok(ConfirmationText {
                action: "tools.memory.remember",
                detail: self.content.clone(),
                place: None,
                replaced: None,
            })
        })
    }

    fn gather<'a>(&'a mut self, context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        self.source = context.memory_source;
        Box::pin(async { Ok(()) })
    }

    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        now: Timestamp,
    ) -> Result<String, ToolError> {
        let id = store
            .remember(&self.content, self.source, now)
            .map_err(storage_error)?;
        Ok(format!("Souvenir retenu, identifiant {}.", id.as_i64()))
    }
}

#[cfg(test)]
mod tests {
    use nexus_storage::MemoryId;

    use super::*;
    use crate::tools::memory::tests::{context, executed};

    #[test]
    fn should_store_trimmed_memory_when_executed() {
        // Arrange
        let (_context, store) = context();
        let call = Remember
            .prepare(&json!({ "content": "  Maman aime le thé vert  " }))
            .expect("entrée valide");

        // Act
        let result = executed(call, &store);

        // Assert
        assert_eq!(
            result.expect("souvenir retenu"),
            "Souvenir retenu, identifiant 1."
        );
        let stored = store
            .lock()
            .expect("verrou libre")
            .memory(MemoryId::from_raw(1))
            .expect("souvenir lu");
        assert_eq!(stored.content, "Maman aime le thé vert");
    }

    #[tokio::test]
    async fn should_name_action_when_summary_requested() {
        // Arrange
        let (context, _store) = context();
        let mut call = Remember
            .prepare(&json!({ "content": "Melvyn joue au foot le mercredi" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(summary.expect("résumé").action, "tools.memory.remember");
    }

    #[tokio::test]
    async fn should_quote_content_when_summary_requested() {
        // Arrange
        let (context, _store) = context();
        let mut call = Remember
            .prepare(&json!({ "content": "Melvyn joue au foot le mercredi" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(
            summary.expect("résumé").detail,
            "Melvyn joue au foot le mercredi"
        );
    }

    #[test]
    fn should_reject_input_when_content_missing() {
        // Arrange
        let input = json!({});

        // Act
        let result = Remember.prepare(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn should_reject_input_when_field_unknown() {
        // Arrange
        let input = json!({ "content": "thé", "pinned": true });

        // Act
        let result = Remember.prepare(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }
}
