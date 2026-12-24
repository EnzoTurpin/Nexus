//! Modifier un souvenir existant.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{MemoryId, MemorySource, ProfileStore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MAX_MEMORY_CHARS, TOO_LONG_MEMORY, agent_error, checked_text, parse, storage_error};
use crate::confirmation::ConfirmationText;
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
    /// Texte montré à l'utilisateur ; la modification n'a lieu que s'il est inchangé.
    shown: Option<String>,
    source: MemorySource,
}

impl Tool for UpdateMemory {
    fn name(&self) -> &'static str {
        "update_memory"
    }

    fn description(&self) -> &'static str {
        "Remplace le texte d'un souvenir devenu faux ou incomplet. L'identifiant vient d'une \
         recherche dans les souvenirs. Le nouveau texte remplace l'ancien en entier et tient en \
         1 000 caractères au plus, sur une seule ligne."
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
            shown: None,
            source: MemorySource::default(),
        }))
    }
}

impl PreparedCall for Updating {
    /// Relit le souvenir pour montrer à l'utilisateur le texte qui sera remplacé.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let memory = context
                .store
                .run(move |store| store.memory(id))
                .await
                .map_err(agent_error)?;
            let text = ConfirmationText {
                action: "tools.memory.update",
                detail: self.content.clone(),
                place: None,
                replaced: Some(memory.content.clone()),
            };
            self.shown = Some(memory.content);
            Ok(text)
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
        let result = match &self.shown {
            Some(shown) => {
                store.update_memory_if_unchanged(self.id, shown, &self.content, self.source, now)
            }
            None => store.update_memory(self.id, &self.content, self.source, now),
        };
        result.map_err(storage_error)?;
        Ok("Souvenir modifié.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::now;
    use crate::tools::memory::tests::{context, executed, remembered};

    fn update_call(id: i64) -> Box<dyn PreparedCall> {
        UpdateMemory
            .prepare(&json!({ "id": id, "content": "Le dentiste est jeudi" }))
            .expect("entrée valide")
    }

    #[tokio::test]
    async fn should_show_old_and_new_text_when_summary_requested() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Le dentiste est mardi");
        let mut call = update_call(id.as_i64());

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(
            {
                let text = summary.expect("résumé");
                (text.replaced, text.detail)
            },
            (
                Some("Le dentiste est mardi".to_owned()),
                "Le dentiste est jeudi".to_owned()
            )
        );
    }

    #[test]
    fn should_update_without_shown_text_when_summary_not_requested() {
        // Arrange
        let (_context, store) = context();
        let id = remembered(&store, "Le dentiste est mardi");

        // Act
        let result = executed(update_call(id.as_i64()), &store);

        // Assert
        assert_eq!(result.expect("souvenir modifié"), "Souvenir modifié.");
        let stored = store.lock().expect("verrou libre").memory(id).expect("lu");
        assert_eq!(stored.content, "Le dentiste est jeudi");
    }

    #[tokio::test]
    async fn should_report_changed_when_memory_updated_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Le dentiste est mardi");
        let mut call = update_call(id.as_i64());
        call.summary(&context).await.expect("résumé");
        store
            .lock()
            .expect("verrou libre")
            .update_memory(
                id,
                "Le dentiste est lundi",
                nexus_storage::MemorySource::default(),
                now(),
            )
            .expect("modifié");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
    }

    #[tokio::test]
    async fn should_report_not_found_when_summarizing_missing_memory() {
        // Arrange
        let (context, _store) = context();
        let mut call = update_call(99);

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert!(matches!(summary, Err(ToolError::NotFound)));
    }

    #[test]
    fn should_reject_input_when_field_unknown() {
        // Arrange
        let input = json!({ "id": 1, "content": "texte", "force": true });

        // Act
        let result = UpdateMemory.prepare(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }
}
