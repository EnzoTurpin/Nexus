//! Outils de la mémoire à long terme du profil (ADR-0010).
//!
//! Les textes viennent du modèle : ils sont validés ici, et le contenu d'un souvenir n'est
//! jamais journalisé.

use nexus_storage::StorageError;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Tool, ToolError};
use crate::error::AgentError;

mod forget;
mod remember;
mod search;
mod update;

/// Longueur maximale d'un souvenir, en caractères.
const MAX_MEMORY_CHARS: usize = 1_000;
/// Longueur maximale d'une recherche, en caractères.
const MAX_QUERY_CHARS: usize = 200;
/// Nombre maximal de souvenirs rendus par une recherche.
const MAX_RESULTS: u32 = 10;

const TOO_LONG_MEMORY: &str = "le souvenir dépasse 1 000 caractères";
const TOO_LONG_QUERY: &str = "la recherche dépasse 200 caractères";

/// Outils de la mémoire, à enregistrer dans le registre.
pub(crate) fn memory_tools() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(search::SearchMemories),
        Box::new(remember::Remember),
        Box::new(update::UpdateMemory),
        Box::new(forget::ForgetMemory),
    ]
}

/// Entrée typée de l'outil ; tout champ inconnu la rend invalide.
fn parse<T: DeserializeOwned>(input: &Value) -> Result<T, ToolError> {
    T::deserialize(input)
        .map_err(|_| ToolError::InvalidInput("l'entrée ne respecte pas le schéma de l'outil"))
}

/// Texte débarrassé de ses blancs aux extrémités, non vide et d'au plus `max` caractères.
fn checked_text(text: &str, max: usize, too_long: &'static str) -> Result<String, ToolError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ToolError::InvalidInput("le texte est vide"));
    }
    if text.chars().count() > max {
        return Err(ToolError::InvalidInput(too_long));
    }
    Ok(text.to_owned())
}

/// Erreur d'outil pour une erreur du stockage : un souvenir absent ou modifié est une erreur
/// métier.
fn storage_error(error: StorageError) -> ToolError {
    match error {
        StorageError::MemoryNotFound => ToolError::NotFound,
        StorageError::MemoryChanged => ToolError::Changed,
        other => ToolError::Failed(AgentError::Storage(other)),
    }
}

/// Erreur d'outil pour une lecture faite par l'agent, hors transaction.
fn agent_error(error: AgentError) -> ToolError {
    match error {
        AgentError::Storage(error) => storage_error(error),
        other => ToolError::Failed(other),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use nexus_storage::{MemoryId, ProfileStore};
    use serde_json::json;

    use super::*;
    use crate::store::SharedStore;
    use crate::test_support::now;
    use crate::tools::ToolContext;

    /// Contexte d'outil sur un stockage en mémoire, qu'il renvoie aussi.
    pub(crate) fn context() -> (ToolContext, Arc<Mutex<ProfileStore>>) {
        let store = Arc::new(Mutex::new(
            ProfileStore::open_in_memory().expect("stockage en mémoire"),
        ));
        let context = ToolContext {
            store: SharedStore::new(Arc::clone(&store)),
        };
        (context, store)
    }

    /// Exécute `call` directement sur le stockage, comme le fait l'agent dans sa transaction.
    pub(crate) fn executed(
        call: Box<dyn crate::tools::PreparedCall>,
        store: &Mutex<ProfileStore>,
    ) -> Result<String, ToolError> {
        call.execute(&mut store.lock().expect("verrou libre"), now())
    }

    pub(crate) fn remembered(store: &Mutex<ProfileStore>, content: &str) -> MemoryId {
        store
            .lock()
            .expect("verrou libre")
            .remember(content, now())
            .expect("souvenir retenu")
    }

    #[test]
    fn should_reject_input_when_field_unknown() {
        // Arrange
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Input {
            #[expect(dead_code, reason = "seul le refus du champ inconnu est vérifié")]
            content: String,
        }
        let input = json!({ "content": "a", "admin": true });

        // Act
        let result = parse::<Input>(&input);

        // Assert
        assert!(matches!(result, Err(ToolError::InvalidInput(_))));
    }

    #[test]
    fn should_reject_text_when_blank() {
        // Arrange
        let text = "   ";

        // Act
        let result = checked_text(text, MAX_MEMORY_CHARS, TOO_LONG_MEMORY);

        // Assert
        assert!(matches!(
            result,
            Err(ToolError::InvalidInput("le texte est vide"))
        ));
    }

    #[test]
    fn should_reject_text_when_longer_than_limit() {
        // Arrange
        let text = "é".repeat(MAX_MEMORY_CHARS + 1);

        // Act
        let result = checked_text(&text, MAX_MEMORY_CHARS, TOO_LONG_MEMORY);

        // Assert
        assert!(matches!(
            result,
            Err(ToolError::InvalidInput(TOO_LONG_MEMORY))
        ));
    }

    #[test]
    fn should_accept_text_when_exactly_at_limit_in_characters() {
        // Arrange
        let text = "é".repeat(MAX_MEMORY_CHARS);

        // Act
        let result = checked_text(&text, MAX_MEMORY_CHARS, TOO_LONG_MEMORY);

        // Assert
        assert_eq!(result.expect("texte accepté"), text);
    }

    #[test]
    fn should_map_missing_memory_to_not_found_when_storage_fails() {
        // Arrange
        let error = AgentError::Storage(StorageError::MemoryNotFound);

        // Act
        let mapped = agent_error(error);

        // Assert
        assert!(matches!(mapped, ToolError::NotFound));
    }

    #[test]
    fn should_map_changed_memory_to_changed_when_storage_fails() {
        // Arrange
        let error = StorageError::MemoryChanged;

        // Act
        let mapped = storage_error(error);

        // Assert
        assert!(matches!(mapped, ToolError::Changed));
    }

    #[test]
    fn should_keep_system_failure_when_storage_unavailable() {
        // Arrange
        let error = AgentError::StoreUnavailable;

        // Act
        let mapped = agent_error(error);

        // Assert
        assert!(matches!(
            mapped,
            ToolError::Failed(AgentError::StoreUnavailable)
        ));
    }
}
