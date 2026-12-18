//! Oublier un souvenir.

use nexus_core::{Capability, RiskLevel};
use nexus_storage::MemoryId;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{parse, storage_error};
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct ForgetMemory;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: i64,
}

struct Forgetting {
    id: MemoryId,
}

impl Tool for ForgetMemory {
    fn name(&self) -> &'static str {
        "forget_memory"
    }

    fn description(&self) -> &'static str {
        "Efface définitivement un souvenir, quand l'utilisateur le demande ou qu'il est devenu \
         inutile. L'identifiant vient d'une recherche dans les souvenirs."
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

    /// L'effacement est définitif : l'index de recherche est lui aussi purgé (ADR-0010).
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
        }))
    }
}

impl PreparedCall for Forgetting {
    /// Relit le souvenir pour montrer à l'utilisateur ce qui sera effacé.
    fn summary<'a>(&'a self, context: &'a ToolContext) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            let memory = context
                .store
                .run(move |store| store.memory(id))
                .await
                .map_err(storage_error)?;
            Ok(format!("Oublier le souvenir « {} »", memory.content))
        })
    }

    fn execute<'a>(
        self: Box<Self>,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move {
            let id = self.id;
            context
                .store
                .run(move |store| store.forget(id))
                .await
                .map_err(storage_error)?;
            Ok("Souvenir oublié.".to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::memory::tests::{context, remembered};

    #[tokio::test]
    async fn should_quote_memory_when_summary_requested() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Code du portail : 1234");
        let call = ForgetMemory
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");

        // Act
        let summary = call.summary(&context).await;

        // Assert
        assert_eq!(
            summary.expect("résumé"),
            "Oublier le souvenir « Code du portail : 1234 »"
        );
    }

    #[tokio::test]
    async fn should_delete_memory_when_executed() {
        // Arrange
        let (context, store) = context();
        let id = remembered(&store, "Code du portail : 1234");
        let call = ForgetMemory
            .prepare(&json!({ "id": id.as_i64() }))
            .expect("entrée valide");

        // Act
        let result = call.execute(&context).await;

        // Assert
        assert_eq!(result.expect("souvenir oublié"), "Souvenir oublié.");
        let read = store.lock().expect("verrou libre").memory(id);
        assert!(read.is_err());
    }

    #[tokio::test]
    async fn should_report_not_found_when_forgetting_missing_memory() {
        // Arrange
        let (context, _store) = context();
        let call = ForgetMemory
            .prepare(&json!({ "id": 42 }))
            .expect("entrée valide");

        // Act
        let result = call.execute(&context).await;

        // Assert
        assert!(matches!(result, Err(ToolError::NotFound)));
    }
}
