//! Blocs que l'API a retirés ou acceptés malgré tout dans l'historique envoyé (ADR-0011).
//!
//! Un bloc de réflexion écarté signale un historique modifié après coup : un défaut à corriger.
//! Le journal garde seulement le type, l'emplacement (`messages.{i}.content.{j}`) et la raison,
//! jamais le contenu du bloc.

use anthropic::types::beta::messages::{BetaInputTransformation, BetaMessage};

/// Raison journalisée pour un type de transformation que le SDK ne connaît pas.
const UNKNOWN_REASON: &str = "inconnue";

/// Ce qui identifie une transformation dans le journal.
#[derive(Debug, PartialEq, Eq)]
struct Described<'a> {
    kind: &'a str,
    path: &'a str,
    reason: &'a str,
}

fn describe(transformation: &BetaInputTransformation) -> Described<'_> {
    let reason = match transformation {
        BetaInputTransformation::ThinkingDropped(value) => value.reason.as_str(),
        BetaInputTransformation::ThinkingMismatchAllowed(value) => value.reason.as_str(),
        // Le SDK ne donne pas accès aux champs d'un type qu'il ignore.
        _ => UNKNOWN_REASON,
    };
    Described {
        kind: transformation.kind(),
        path: transformation.path().unwrap_or_default(),
        reason,
    }
}

/// Journalise chaque transformation de la réponse, une ligne par bloc.
pub(crate) fn log_transformations(message: &BetaMessage) {
    for transformation in message.input_transformations.iter().flatten() {
        let Described { kind, path, reason } = describe(transformation);
        tracing::warn!(
            kind,
            path,
            reason,
            "l'API a transformé un bloc de l'historique"
        );
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn transformation(value: serde_json::Value) -> BetaInputTransformation {
        serde_json::from_value(value).expect("transformation valide")
    }

    #[test]
    fn should_describe_dropped_block_when_thinking_dropped() {
        // Arrange
        let dropped = transformation(json!({
            "type": "thinking_dropped",
            "path": "messages.3.content.0",
            "reason": "prefix_binding_mismatch",
        }));

        // Act
        let described = describe(&dropped);

        // Assert
        assert_eq!(
            described,
            Described {
                kind: "thinking_dropped",
                path: "messages.3.content.0",
                reason: "prefix_binding_mismatch",
            }
        );
    }

    #[test]
    fn should_describe_allowed_block_when_mismatch_allowed() {
        // Arrange
        let allowed = transformation(json!({
            "type": "thinking_mismatch_allowed",
            "path": "messages.1.content.2",
            "reason": "model_binding_mismatch",
        }));

        // Act
        let described = describe(&allowed);

        // Assert
        assert_eq!(described.reason, "model_binding_mismatch");
    }

    #[test]
    fn should_keep_kind_and_path_when_transformation_unknown() {
        // Arrange
        let unknown = transformation(json!({
            "type": "tool_dropped",
            "path": "messages.0.content.1",
            "reason": "nouvelle_raison",
        }));

        // Act
        let described = describe(&unknown);

        // Assert
        assert_eq!(
            described,
            Described {
                kind: "tool_dropped",
                path: "messages.0.content.1",
                reason: UNKNOWN_REASON,
            }
        );
    }
}
