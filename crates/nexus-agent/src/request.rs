//! Requête envoyée à l'API pour un tour (ADR-0004, ADR-0005, ADR-0011).

use anthropic::types::beta::messages::{
    BetaCacheControl, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig,
    BetaThinkingBlockBinding, BetaThinkingConfigAdaptive, BetaThinkingConfigParam,
    BetaThinkingPrefixMismatchBehavior, BetaToolUnion, MessageCreateParams, MessageCreateSystem,
};
use nexus_storage::{Configuration, RequestContext, StoredMessage};

use crate::betas::betas;
use crate::error::AgentError;
use crate::history::decode;
use crate::model::{EFFORT, MAX_TOKENS, MODEL};

/// Requête qui envoie la conversation `context` à Claude.
pub(crate) fn build_request(context: &RequestContext) -> Result<MessageCreateParams, AgentError> {
    let messages = decode_all(&context.messages)?;
    // Si Opus 5.5 refuse, l'API choisit elle-même le modèle de repli (ADR-0005).
    Ok(base_request(messages, &context.configuration)?.fallbacks(BetaFallbacksParam::Default))
}

/// Messages enregistrés, relus dans l'ordre.
pub(crate) fn decode_all(messages: &[StoredMessage]) -> Result<Vec<BetaMessageParam>, AgentError> {
    messages
        .iter()
        .map(|message| decode(&message.body))
        .collect()
}

/// Requête commune aux réponses et aux compactions : même modèle, même prompt système, mêmes
/// outils et même réflexion, comme l'exige la compaction (ADR-0011).
pub(crate) fn base_request(
    messages: Vec<BetaMessageParam>,
    configuration: &Configuration,
) -> Result<MessageCreateParams, AgentError> {
    let system: MessageCreateSystem =
        serde_json::from_str(&configuration.system).map_err(|_| AgentError::CorruptHistory)?;
    let tools: Vec<BetaToolUnion> =
        serde_json::from_str(&configuration.tools).map_err(|_| AgentError::CorruptHistory)?;
    let params = MessageCreateParams::new(MODEL, messages, MAX_TOKENS)
        .system(system)
        .thinking(thinking())
        .output_config(BetaOutputConfig::new().effort(EFFORT))
        // Cache automatique de 5 minutes sur tout le préfixe de la conversation.
        .cache_control(BetaCacheControl::ephemeral())
        .betas(betas());
    Ok(if tools.is_empty() {
        params
    } else {
        params.tools(tools)
    })
}

/// Réflexion adaptative. Un bloc de réflexion que l'API ne peut plus vérifier est écarté au lieu
/// de faire échouer la requête (ADR-0011) ; l'agent journalise chaque bloc écarté.
pub(crate) fn thinking() -> BetaThinkingConfigParam {
    let binding = BetaThinkingBlockBinding::new()
        .prefix_mismatch_behavior(BetaThinkingPrefixMismatchBehavior::DropBlock);
    BetaThinkingConfigParam::Adaptive(BetaThinkingConfigAdaptive::new().block_binding(binding))
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use nexus_storage::{Configuration, NewMessage, ProfileStore, Role};
    use serde_json::{Value, json};

    use super::*;

    fn context(tools: &str, bodies: &[&str]) -> RequestContext {
        let mut store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        let configuration = Configuration {
            system: r#""Tu es NEXUS.""#.to_owned(),
            tools: tools.to_owned(),
        };
        let conversation = store
            .open_conversation(&configuration, Timestamp::UNIX_EPOCH)
            .expect("conversation ouverte");
        for body in bodies {
            let message = NewMessage {
                role: Role::User,
                body: (*body).to_owned(),
                search_text: String::new(),
            };
            store
                .append_message(conversation, &message, Timestamp::UNIX_EPOCH)
                .expect("message ajouté");
        }
        store.request_context(conversation).expect("contexte lu")
    }

    fn request_json(context: &RequestContext) -> Value {
        let params = build_request(context).expect("requête construite");
        serde_json::to_value(&params).expect("JSON")
    }

    #[test]
    fn should_send_frozen_system_when_building_request() {
        // Arrange
        let context = context("[]", &[r#"{"role":"user","content":"Bonjour"}"#]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(json["system"], "Tu es NEXUS.");
    }

    #[test]
    fn should_send_stored_messages_unchanged_when_building_request() {
        // Arrange
        let context = context("[]", &[r#"{"role":"user","content":"Bonjour"}"#]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(
            json["messages"],
            json!([{ "role": "user", "content": "Bonjour" }])
        );
    }

    #[test]
    fn should_request_default_fallbacks_when_building_request() {
        // Arrange
        let context = context("[]", &[]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(json["fallbacks"], "default");
    }

    #[test]
    fn should_set_drop_block_binding_when_building_request() {
        // Arrange
        let context = context("[]", &[]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(
            json["thinking"],
            json!({ "type": "adaptive",
                    "block_binding": { "prefix_mismatch_behavior": "drop_block" } })
        );
    }

    #[test]
    fn should_send_low_effort_when_building_request() {
        // Arrange
        let context = context("[]", &[]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(json["output_config"]["effort"], "low");
    }

    #[test]
    fn should_omit_tools_when_tool_list_is_empty() {
        // Arrange
        let context = context("[]", &[]);

        // Act
        let json = request_json(&context);

        // Assert
        assert!(json.get("tools").is_none());
    }

    #[test]
    fn should_send_stored_tools_when_tool_list_is_not_empty() {
        // Arrange
        let tools = r#"[{"name":"horloge","input_schema":{"type":"object"}}]"#;
        let context = context(tools, &[]);

        // Act
        let json = request_json(&context);

        // Assert
        assert_eq!(json["tools"][0]["name"], "horloge");
    }

    #[test]
    fn should_fail_with_corrupt_history_when_stored_tools_are_invalid() {
        // Arrange
        let context = context(r#"{"pas":"une liste"}"#, &[]);

        // Act
        let result = build_request(&context);

        // Assert
        assert!(matches!(result, Err(AgentError::CorruptHistory)));
    }
}
