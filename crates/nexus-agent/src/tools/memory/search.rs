//! Recherche dans les souvenirs du profil.

use nexus_core::{Capability, RiskLevel};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MAX_QUERY_CHARS, MAX_RESULTS, TOO_LONG_QUERY, checked_text, parse, storage_error};
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

pub(super) struct SearchMemories;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    query: String,
}

struct Search {
    query: String,
}

impl Tool for SearchMemories {
    fn name(&self) -> &'static str {
        "search_memories"
    }

    fn description(&self) -> &'static str {
        "Cherche dans la mémoire à long terme du profil les souvenirs qui contiennent ces mots. \
         Rend au plus 10 souvenirs, chacun avec son identifiant, à utiliser pour le modifier ou \
         l'oublier. Cherche avant de retenir un fait, pour ne pas le retenir deux fois."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Mots à chercher, 200 caractères au plus."
                }
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Read
    }

    fn capability(&self) -> Capability {
        Capability::Memory
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        let query = checked_text(&input.query, MAX_QUERY_CHARS, TOO_LONG_QUERY)?;
        Ok(Box::new(Search { query }))
    }
}

impl PreparedCall for Search {
    fn summary<'a>(
        &'a self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move { Ok(format!("Chercher dans les souvenirs : « {} »", self.query)) })
    }

    fn execute<'a>(
        self: Box<Self>,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<String, ToolError>> {
        Box::pin(async move {
            let query = self.query;
            let memories = context
                .store
                .run(move |store| store.search_memories(&query, MAX_RESULTS))
                .await
                .map_err(storage_error)?;
            if memories.is_empty() {
                return Ok("Aucun souvenir ne correspond.".to_owned());
            }
            let found: Vec<Value> = memories
                .iter()
                .map(|memory| json!({ "id": memory.id.as_i64(), "content": memory.content }))
                .collect();
            Ok(Value::Array(found).to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::memory::tests::{context, remembered};

    async fn run(query: &str) -> (Result<String, ToolError>, i64) {
        let (context, store) = context();
        let id = remembered(&store, "Le code du portail est 1234");
        let call = SearchMemories
            .prepare(&json!({ "query": query }))
            .expect("entrée valide");
        (call.execute(&context).await, id.as_i64())
    }

    #[tokio::test]
    async fn should_return_matching_memory_with_id_when_found() {
        // Arrange
        let query = "portail";

        // Act
        let (result, id) = run(query).await;

        // Assert
        let found: Value = serde_json::from_str(&result.expect("recherche faite")).expect("JSON");
        assert_eq!(
            found,
            json!([{ "id": id, "content": "Le code du portail est 1234" }])
        );
    }

    #[tokio::test]
    async fn should_say_nothing_matches_when_no_memory_found() {
        // Arrange
        let query = "anniversaire";

        // Act
        let (result, _) = run(query).await;

        // Assert
        assert_eq!(
            result.expect("recherche faite"),
            "Aucun souvenir ne correspond."
        );
    }

    #[test]
    fn should_reject_query_when_longer_than_limit() {
        // Arrange
        let input = json!({ "query": "a".repeat(MAX_QUERY_CHARS + 1) });

        // Act
        let result = SearchMemories.prepare(&input);

        // Assert
        assert!(matches!(
            result,
            Err(ToolError::InvalidInput(TOO_LONG_QUERY))
        ));
    }
}
