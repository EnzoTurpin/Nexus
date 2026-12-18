//! Historique : chaque message est enregistré tel qu'il sera renvoyé à l'API (ADR-0004).
//!
//! Le corps enregistré est le JSON exact du message. Relu, il se renvoie à l'identique : le
//! préfixe des requêtes ne change jamais, ce qui garde le cache et la réflexion valides.

use anthropic::types::beta::messages::{
    BetaContentBlock, BetaMessage, BetaMessageContentParam, BetaMessageParam,
    BetaToolResultBlockParam,
};
use nexus_storage::{NewMessage, Role};
use serde_json::{Map, Value};

use crate::error::AgentError;

/// Blocs à retirer avant le dernier bloc `fallback` : l'API les refuse une fois le modèle changé
/// en cours de réponse.
const DROPPED_BEFORE_FALLBACK: [&str; 4] = [
    "thinking",
    "redacted_thinking",
    "connector_text",
    "tool_use",
];

/// Message à enregistrer pour `param`.
pub(crate) fn encode(param: &BetaMessageParam) -> Result<NewMessage, AgentError> {
    let role = match param {
        BetaMessageParam::User(_) => Role::User,
        BetaMessageParam::Assistant(_) => Role::Assistant,
        BetaMessageParam::System(_) => Role::System,
        _ => return Err(AgentError::Encoding),
    };
    let json = serde_json::to_value(param).map_err(|_| AgentError::Encoding)?;
    let body = serde_json::to_string(&json).map_err(|_| AgentError::Encoding)?;
    let search_text = match role {
        // Le message de date n'apporte rien à la recherche dans les conversations.
        Role::System => String::new(),
        Role::User | Role::Assistant => searchable_text(&json["content"]),
    };
    Ok(NewMessage {
        role,
        body,
        search_text,
    })
}

/// Message relu depuis son corps enregistré.
pub(crate) fn decode(body: &str) -> Result<BetaMessageParam, AgentError> {
    match serde_json::from_str(body) {
        Ok(BetaMessageParam::Unknown(_)) | Err(_) => Err(AgentError::CorruptHistory),
        Ok(param) => Ok(param),
    }
}

/// Clé sous laquelle le SDK range l'entrée illisible d'un appel coupé en cours de réponse.
const CUT_INPUT_KEY: &str = "INVALID_JSON";

/// Prépare une réponse complète pour l'historique, où elle sera renvoyée telle quelle.
///
/// Après un repli en cours de réponse, les blocs que l'API refuse avant le dernier bloc
/// `fallback` sont retirés ; le bloc `fallback` reste à sa place. L'entrée illisible d'un
/// appel coupé par la longueur maximale devient `{}`, que l'API accepte de relire.
pub(crate) fn prepare_reply(message: &mut BetaMessage) {
    drop_refused_blocks(message);
    for block in &mut message.content {
        if let BetaContentBlock::ToolUse(call) = block
            && call.input.get(CUT_INPUT_KEY).is_some()
        {
            call.input = Value::Object(Map::new());
        }
    }
}

/// Retire de `message` les blocs que l'API refuse avant le dernier bloc `fallback` : ils viennent
/// du modèle qui a refusé, et ses appels d'outil ne doivent pas être exécutés.
fn drop_refused_blocks(message: &mut BetaMessage) {
    let last_fallback = message
        .content
        .iter()
        .rposition(|block| block.kind() == "fallback");
    if let Some(boundary) = last_fallback {
        let mut index = 0;
        message.content.retain(|block| {
            let keep = index >= boundary || !DROPPED_BEFORE_FALLBACK.contains(&block.kind());
            index += 1;
            keep
        });
    }
}

/// Message `user` qui renvoie à Claude les résultats d'outil, dans l'ordre des appels.
pub(crate) fn tool_results_message(results: Vec<BetaToolResultBlockParam>) -> BetaMessageParam {
    let blocks = results.into_iter().map(Into::into).collect();
    BetaMessageParam::user(BetaMessageContentParam::Blocks(blocks))
}

/// Texte cherchable d'un contenu : la chaîne seule, ou les blocs de texte, un par ligne.
fn searchable_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn reply_param(mut message: BetaMessage) -> BetaMessageParam {
        prepare_reply(&mut message);
        BetaMessageParam::from(message)
    }

    #[test]
    fn should_replace_cut_tool_input_with_empty_object_when_reply_prepared() {
        // Arrange
        let mut message = assistant(json!([{ "type": "tool_use", "id": "toolu_1",
            "name": "remember", "input": { "INVALID_JSON": "{\"content\": \"th" } }]));

        // Act
        prepare_reply(&mut message);

        // Assert
        let json = serde_json::to_value(&message).expect("JSON");
        assert_eq!(json["content"][0]["input"], json!({}));
    }

    #[test]
    fn should_keep_tool_input_when_it_parsed() {
        // Arrange
        let mut message = assistant(json!([{ "type": "tool_use", "id": "toolu_1",
            "name": "remember", "input": { "content": "thé" } }]));

        // Act
        prepare_reply(&mut message);

        // Assert
        let json = serde_json::to_value(&message).expect("JSON");
        assert_eq!(json["content"][0]["input"], json!({ "content": "thé" }));
    }

    fn assistant(content: Value) -> BetaMessage {
        serde_json::from_value(json!({
            "id": "msg_test", "type": "message", "role": "assistant",
            "model": "claude-opus-5-5", "content": content,
            "stop_reason": "end_turn", "stop_sequence": null,
            "usage": { "input_tokens": 1, "output_tokens": 1 }
        }))
        .expect("message valide")
    }

    fn block_types(param: &BetaMessageParam) -> Vec<String> {
        let json = serde_json::to_value(param).expect("JSON");
        json["content"]
            .as_array()
            .expect("blocs")
            .iter()
            .map(|block| block["type"].as_str().expect("type").to_owned())
            .collect()
    }

    fn thinking() -> Value {
        json!({ "type": "thinking", "thinking": "", "signature": "sig-abc" })
    }

    fn fallback() -> Value {
        json!({ "type": "fallback", "from": { "model": "claude-opus-5-5" },
                "to": { "model": "claude-opus-5" }, "trigger": { "type": "refusal" } })
    }

    #[test]
    fn should_round_trip_user_message_unchanged_when_stored_and_reloaded() {
        // Arrange
        let param = BetaMessageParam::user("Bonjour NEXUS");

        // Act
        let reloaded = decode(&encode(&param).expect("encodé").body).expect("relu");

        // Assert
        assert_eq!(reloaded, param);
    }

    #[test]
    fn should_round_trip_thinking_signature_when_stored_and_reloaded() {
        // Arrange
        let param = reply_param(assistant(
            json!([thinking(), { "type": "text", "text": "Oui" }]),
        ));

        // Act
        let body = encode(&param).expect("encodé").body;

        // Assert
        let json: Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(json["content"][0]["signature"], "sig-abc");
    }

    #[test]
    fn should_round_trip_assistant_reply_unchanged_when_it_fell_back() {
        // Arrange
        let param = reply_param(assistant(json!([
            fallback(),
            thinking(),
            { "type": "text", "text": "Oui" }
        ])));
        let body = encode(&param).expect("encodé").body;

        // Act
        let reloaded = encode(&decode(&body).expect("relu"))
            .expect("réencodé")
            .body;

        // Assert
        assert_eq!(reloaded, body);
    }

    #[test]
    fn should_not_add_null_fields_when_minimal_message_serialized() {
        // Arrange
        let param = BetaMessageParam::user("Salut");

        // Act
        let body = encode(&param).expect("encodé").body;

        // Assert
        assert_eq!(body, r#"{"role":"user","content":"Salut"}"#);
    }

    #[test]
    fn should_index_only_text_blocks_when_building_search_text() {
        // Arrange
        let param = reply_param(assistant(json!([
            thinking(),
            { "type": "text", "text": "Il fait beau" },
            { "type": "text", "text": "à Paris" }
        ])));

        // Act
        let message = encode(&param).expect("encodé");

        // Assert
        assert_eq!(message.search_text, "Il fait beau\nà Paris");
    }

    #[test]
    fn should_leave_search_text_empty_when_message_is_system() {
        // Arrange
        let param = BetaMessageParam::system("Date et heure à Paris");

        // Act
        let message = encode(&param).expect("encodé");

        // Assert
        assert_eq!(
            (message.role, message.search_text.as_str()),
            (Role::System, "")
        );
    }

    #[test]
    fn should_drop_thinking_before_last_fallback_when_turn_fell_back() {
        // Arrange
        let message = assistant(json!([thinking(), fallback(), { "type": "text", "text": "Oui" }]));

        // Act
        let param = reply_param(message);

        // Assert
        assert_eq!(block_types(&param), ["fallback", "text"]);
    }

    #[test]
    fn should_keep_thinking_after_fallback_when_turn_fell_back() {
        // Arrange
        let message = assistant(json!([fallback(), thinking(), { "type": "text", "text": "Oui" }]));

        // Act
        let param = reply_param(message);

        // Assert
        assert_eq!(block_types(&param), ["fallback", "thinking", "text"]);
    }

    #[test]
    fn should_keep_message_unchanged_when_no_fallback_block() {
        // Arrange
        let message = assistant(json!([thinking(), { "type": "text", "text": "Oui" }]));

        // Act
        let param = reply_param(message);

        // Assert
        assert_eq!(block_types(&param), ["thinking", "text"]);
    }

    #[test]
    fn should_fail_with_corrupt_history_when_body_is_not_a_message() {
        // Arrange
        let body = r#"{"role":"inconnu","content":"x"}"#;

        // Act
        let result = decode(body);

        // Assert
        assert!(matches!(result, Err(AgentError::CorruptHistory)));
    }

    #[test]
    fn should_fail_with_corrupt_history_when_body_is_not_json() {
        // Arrange
        let body = "pas du JSON";

        // Act
        let result = decode(body);

        // Assert
        assert!(matches!(result, Err(AgentError::CorruptHistory)));
    }
}
