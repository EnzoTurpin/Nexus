//! Oublier un souvenir.

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{MemoryId, ProfileStore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{agent_error, parse, storage_error};
use crate::confirmation::ConfirmationText;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct ForgetMemory;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
}

struct Forgetting {
    id: MemoryId,
    /// Texte montré à l'utilisateur ; l'oubli n'a lieu que s'il est inchangé.
    shown: Option<String>,
}

impl Tool for ForgetMemory {
    fn name(&self) -> &'static str {
        "forget_memory"
    }

    fn description(&self) -> &'static str {
        "Efface un souvenir de la mémoire à long terme, quand l'utilisateur le demande ou qu'il \
         est devenu inutile. L'identifiant vient d'une recherche dans les souvenirs. Les \
         conversations passées gardent le texte là où il a été dit : ne prétends pas qu'il a \
         disparu partout."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "Identifiant du souvenir." }
            },
            "required": ["id"],
            "additionalProperties": false
        })
    }

    /// L'effacement de la mémoire est définitif, index de recherche compris ; les conversations
    /// passées gardent le texte (ADR-0010).
    fn risk(&self) -> RiskLevel {
        RiskLevel::Critical
    }

    fn capability(&self) -> Capability {
        Capability::Memory
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Forgetting {
            id: MemoryId::from_raw(input.id),
            shown: None,
        }))
    }
}

impl PreparedCall for Forgetting {
    /// Relit le souvenir pour montrer à l'utilisateur ce qui sera effacé.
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
                action: "tools.memory.forget",
                detail: memory.content.clone(),
                place: None,
                replaced: None,
            };
            self.shown = Some(memory.content);
            Ok(text)
        })
    }

    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        let result = match &self.shown {
            Some(shown) => store.forget_if_unchanged(self.id, shown),
            None => store.forget(self.id),
        };
        result.map_err(storage_error)?;
        Ok("Souvenir oublié.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::now;
    use crate::tools::memory::tests::{context, executed, remembered};

    fn forget_call(id: i64) -> Box<dyn PreparedCall> {
        ForgetMemory
            .prepare(&json!({ "id": id }))
            .expect("entrée valide")
    }

    #[tokio::test]
    async fn should_quote_memory_when_summary_requested() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Code du portail : 1234");
        let mut call = forget_call(id.as_i64());

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(summary.expect("résumé").detail, "Code du portail : 1234");
    }

    #[tokio::test]
    async fn should_delete_memory_when_unchanged_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Code du portail : 1234");
        let mut call = forget_call(id.as_i64());
        call.summary(&context).await.expect("résumé");

        // Act
        let result = executed(call, &store);

        // Assert
        assert_eq!(result.expect("souvenir oublié"), "Souvenir oublié.");
        let read = store.lock().expect("verrou libre").memory(id);
        assert!(read.is_err());
    }

    #[tokio::test]
    async fn should_keep_memory_when_changed_after_summary() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Code du portail : 1234");
        let mut call = forget_call(id.as_i64());
        call.summary(&context).await.expect("résumé");
        store
            .lock()
            .expect("verrou libre")
            .update_memory(
                id,
                "Code du portail : 5678",
                nexus_storage::MemorySource::default(),
                now(),
            )
            .expect("modifié");

        // Act
        let result = executed(call, &store);

        // Assert
        assert!(matches!(result, Err(ToolError::Changed)));
        assert!(store.lock().expect("verrou libre").memory(id).is_ok());
    }

    #[test]
    fn should_report_not_found_when_forgetting_missing_memory() {
        // Arrange
        let (_context, store) = context();

        // Act
        let result = executed(forget_call(42), &store);

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }

    #[test]
    fn should_mention_past_conversations_when_forget_described() {
        // Arrange
        let tool = ForgetMemory;

        // Act
        let description = tool.description();

        // Assert
        assert!(description.contains("conversations passées"));
        assert!(!description.contains("définitivement"));
    }

    #[test]
    fn should_reject_input_when_field_unknown() {
        // Arrange
        let input = json!({ "id": 1, "everywhere": true });

        // Act
        let result = ForgetMemory.prepare(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }
}
