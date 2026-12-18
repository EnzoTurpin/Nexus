//! Réparation de la fin de l'historique avant un nouveau tour (ADR-0004).
//!
//! L'historique est en ajout seul : ce qu'une interruption ou un plantage a laissé incomplet se
//! corrige en ajoutant des messages, jamais en en retirant.

use anthropic::types::beta::messages::{BetaMessageParam, BetaToolResultBlockParam};
use nexus_storage::{NewMessage, Role, StoredMessage};

use crate::error::AgentError;
use crate::history::{decode, encode, tool_results_message};

/// Réponse enregistrée à la place d'une réponse interrompue, qui n'est pas conservée : un message
/// système doit être suivi d'une réponse de Claude.
const INTERRUPTED_REPLY: &str = "(réponse interrompue)";

/// Résultat donné à un appel d'outil resté sans réponse.
pub(crate) const INTERRUPTED_CALL: &str = "Appel interrompu avant son résultat : son issue est inconnue. Ne le relance pas sans \
     nouvelle demande.";

/// Messages à ajouter après `last` pour que la conversation reste une suite valide.
pub(super) fn repair_messages(last: Option<&StoredMessage>) -> Result<Vec<NewMessage>, AgentError> {
    let Some(last) = last else {
        return Ok(Vec::new());
    };
    let repair = match last.role {
        Role::System => Some(BetaMessageParam::assistant(INTERRUPTED_REPLY)),
        Role::Assistant => unanswered_calls(&decode(&last.body)?)?,
        Role::User => None,
    };
    if repair.is_some() {
        tracing::info!("fin de l'historique réparée avant le tour");
    }
    repair.iter().map(encode).collect()
}

/// Résultats d'erreur pour les appels d'outil d'une réponse de Claude, s'il y en a.
fn unanswered_calls(reply: &BetaMessageParam) -> Result<Option<BetaMessageParam>, AgentError> {
    let json = serde_json::to_value(reply).map_err(|_| AgentError::Encoding)?;
    let Some(blocks) = json["content"].as_array() else {
        return Ok(None);
    };
    let results: Vec<BetaToolResultBlockParam> = blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .filter_map(|block| block["id"].as_str())
        .map(|id| {
            BetaToolResultBlockParam::new(id)
                .content(INTERRUPTED_CALL)
                .is_error(true)
        })
        .collect();
    Ok((!results.is_empty()).then(|| tool_results_message(results)))
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use nexus_storage::{MessageKind, ProfileStore};
    use serde_json::{Value, json};

    use super::*;

    fn stored(param: &BetaMessageParam) -> StoredMessage {
        let mut store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        let configuration = crate::configuration::current_configuration(
            &crate::tools::registry::ToolRegistry::empty(),
        );
        let conversation = store
            .open_conversation(&configuration, Timestamp::UNIX_EPOCH)
            .expect("conversation ouverte");
        let message = encode(param).expect("encodé");
        store
            .append_message(conversation, &message, Timestamp::UNIX_EPOCH)
            .expect("message ajouté");
        let mut context = store.request_context(conversation).expect("contexte lu");
        context.messages.pop().expect("message relu")
    }

    fn repaired_json(last: &BetaMessageParam) -> Vec<Value> {
        let stored = stored(last);
        assert_eq!(stored.kind, MessageKind::Message);
        repair_messages(Some(&stored))
            .expect("réparation calculée")
            .iter()
            .map(|message| serde_json::from_str(&message.body).expect("JSON"))
            .collect()
    }

    fn assistant_calling(ids: &[&str]) -> BetaMessageParam {
        let calls: Vec<Value> = ids
            .iter()
            .map(|id| json!({ "type": "tool_use", "id": id, "name": "remember", "input": {} }))
            .collect();
        serde_json::from_value(json!({ "role": "assistant", "content": calls })).expect("message")
    }

    #[test]
    fn should_follow_date_message_with_assistant_when_turn_was_interrupted() {
        // Arrange
        let last = BetaMessageParam::system("Date et heure à Paris");

        // Act
        let repairs = repaired_json(&last);

        // Assert
        assert_eq!(
            repairs,
            [json!({ "role": "assistant", "content": INTERRUPTED_REPLY })]
        );
    }

    #[test]
    fn should_answer_dangling_calls_when_previous_turn_crashed() {
        // Arrange
        let last = assistant_calling(&["toolu_1", "toolu_2"]);

        // Act
        let repairs = repaired_json(&last);

        // Assert
        let ids: Vec<&Value> = repairs[0]["content"]
            .as_array()
            .expect("blocs")
            .iter()
            .map(|block| &block["tool_use_id"])
            .collect();
        assert_eq!(ids, [&json!("toolu_1"), &json!("toolu_2")]);
        assert_eq!(repairs[0]["content"][0]["is_error"], true);
    }

    #[test]
    fn should_leave_history_unchanged_when_last_reply_has_no_call() {
        // Arrange
        let last = BetaMessageParam::assistant("Bonjour !");

        // Act
        let repairs = repaired_json(&last);

        // Assert
        assert!(repairs.is_empty());
    }

    #[test]
    fn should_leave_history_unchanged_when_last_message_is_user() {
        // Arrange
        let last = BetaMessageParam::user("Bonjour");

        // Act
        let repairs = repaired_json(&last);

        // Assert
        assert!(repairs.is_empty());
    }

    #[test]
    fn should_leave_history_unchanged_when_conversation_is_empty() {
        // Arrange
        let last = None;

        // Act
        let repairs = repair_messages(last).expect("réparation calculée");

        // Assert
        assert!(repairs.is_empty());
    }
}
