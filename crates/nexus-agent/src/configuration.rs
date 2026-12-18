//! Configuration envoyée au début de chaque requête : prompt système et outils (ADR-0004).
//!
//! Elle est figée à l'ouverture d'une conversation et relue telle quelle ensuite : le cache de
//! l'API couvre ce début de requête, qui ne doit jamais changer d'un tour à l'autre.

use nexus_storage::Configuration;
use serde_json::Value;

/// Prompt système de NEXUS. Le contexte variable, comme la date, passe par des messages système
/// ajoutés à la conversation, jamais par ce texte.
const SYSTEM_PROMPT: &str = "Tu es NEXUS, l'assistant personnel d'une famille, sur son PC \
Windows. Tu réponds en français, de façon claire et concise, sur un ton chaleureux. Quand tu ne \
sais pas, tu le dis. Des messages système te donnent la date et l'heure à Paris.";

/// Liste d'outils, au format JSON de l'API. Aucun outil pour le moment.
const NO_TOOLS: &str = "[]";

/// Configuration courante, à figer dans une nouvelle conversation. Le prompt système est
/// enregistré au format JSON du champ `system` de l'API.
pub(crate) fn current_configuration() -> Configuration {
    Configuration {
        system: Value::String(SYSTEM_PROMPT.to_owned()).to_string(),
        tools: NO_TOOLS.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_identically_when_built_twice() {
        // Arrange
        let first = current_configuration();

        // Act
        let second = current_configuration();

        // Assert
        assert_eq!((first.system, first.tools), (second.system, second.tools));
    }

    #[test]
    fn should_store_system_prompt_as_json_string_when_built() {
        // Arrange
        let configuration = current_configuration();

        // Act
        let system: Value = serde_json::from_str(&configuration.system).expect("JSON valide");

        // Assert
        assert_eq!(system, Value::String(SYSTEM_PROMPT.to_owned()));
    }

    #[test]
    fn should_store_empty_tool_list_when_no_tool_registered() {
        // Arrange
        let configuration = current_configuration();

        // Act
        let tools: serde_json::Value =
            serde_json::from_str(&configuration.tools).expect("JSON valide");

        // Assert
        assert_eq!(tools, serde_json::json!([]));
    }
}
