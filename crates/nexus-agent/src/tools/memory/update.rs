//! Modifier un souvenir existant.

use nexus_core::{Capability, RiskLevel};
use nexus_storage::MemoryId;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MAX_MEMORY_CHARS, TOO_LONG_MEMORY, checked_text, parse, storage_error};
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct UpdateMemory;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
    content: String,
}

struct Updating {
    id: MemoryId,
    content: String,
}

impl Tool for UpdateMemory {
    fn name(&self) -> &'static str {
        "update_memory"
    }

    fn description(&self) -> &'static str {
        "Remplace le texte d'un souvenir devenu faux ou incomplet. L'identifiant vient d'une \
         recherche dans les souvenirs. Le nouveau texte remplace l'ancien en entier et tient en \
         1 000 caractères au plus."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant du souvenir." },
                "content": { "type": "string", "description": "Nouveau texte complet." }
            },
            "required": ["id", "content"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Sensitive
    }

    fn capability(&self) -> Capability {
        Capability::Memory
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        let content = checked_text(&input.content, MAX_MEMORY_CHARS, TOO_LONG_MEMORY)?;
        Ok(Box::new(Updating {
            id: MemoryId::from_raw(input.id),
            content,
        }))
    }
}

impl PreparedCall for Updating {
    /// Relit le souvenir pour montrer à l'utilisateur le texte qui sera remplacé.
    fn summary<'a>(&'a self, context: &'a ToolContext) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let memory = context
                .store
                .run(move |store| store.memory(id))
                .await
                .map_err(storage_error)?;
            Ok(format!(
                "Remplacer le souvenir « {} » par « {} »",
                memory.content, self.content
            ))
        })
    }

    fn execute<'a>(
        self: Box<Self>,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move {
            let (id, content, now) = (self.id, self.content, context.now);
            context
                .store
                .run(move |store| store.update_memory(id, &content, now))
                .await
                .map_err(storage_error)?;
            Ok("Souvenir modifié.".to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::memory::tests::{context, remembered};

    #[tokio::test]
    async fn should_show_old_and_new_text_when_summary_requested() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Le dentiste est mardi");
        let call = UpdateMemory
            .prepare(&json!({ "id": id.as_i64(), "content": "Le dentiste est jeudi" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(
            summary.expect("résumé"),
            "Remplacer le souvenir « Le dentiste est mardi » par « Le dentiste est jeudi »"
        );
    }

    #[tokio::test]
    async fn should_replace_content_when_executed() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Le dentiste est mardi");
        let call = UpdateMemory
            .prepare(&json!({ "id": id.as_i64(), "content": "Le dentiste est jeudi" }))
            .expect("entrée valide");

        // Act
        let result = call.execute(&context).await;

        // Assert
        assert_eq!(result.expect("souvenir modifié"), "Souvenir modifié.");
        let stored = store
            .lock()
            .expect("verrou libre")
            .memory(id)
            .expect("souvenir lu");
        assert_eq!(stored.content, "Le dentiste est jeudi");
    }

    #[tokio::test]
    async fn should_report_not_found_when_summarizing_missing_memory() {
        // Arrange
        let (context, _store) = context();
        let call = UpdateMemory
            .prepare(&json!({ "id": 99, "content": "texte" }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert!(matches!(summary, Err(ToolError::NotFound)));
    }
}
