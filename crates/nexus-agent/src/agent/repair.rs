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

/// Appel d'outil resté sans résultat. Son nom vient du modèle : il n'est jamais journalisé.
pub(super) struct OrphanCall {
    pub(super) id: String,
    pub(super) name: String,
}

/// Messages à ajouter pour réparer la fin de l'historique, et appels qu'ils referment.
#[derive(Default)]
pub(super) struct Repair {
    pub(super) messages: Vec<NewMessage>,
    pub(super) orphans: Vec<OrphanCall>,
}

/// Réparation à ajouter après `last` pour que la conversation reste une suite valide.
pub(super) fn repair_messages(last: Option<&StoredMessage>) -> Result<Repair, AgentError> {
    let Some(last) = last else {
        return Ok(Repair::default());
    };
    let (message, orphans) = match last.role {
        Role::System => (
            Some(BetaMessageParam::assistant(INTERRUPTED_REPLY)),
            Vec::new(),
        ),
        Role::Assistant => unanswered_calls(&decode(&last.body)?)?,
        Role::User => (None, Vec::new()),
    };
    if message.is_some() {
        tracing::info!(
            orphans = orphans.len(),
            "fin de l'historique réparée avant le tour"
        );
    }
    let messages = message.iter().map(encode).collect::<Result<_, _>>()?;
    Ok(Repair { messages, orphans })
}

/// Résultats d'erreur pour les appels d'outil d'une réponse de Claude, s'il y en a.
fn unanswered_calls(
    reply: &BetaMessageParam,
) -> Result<(Option<BetaMessageParam>, Vec<OrphanCall>), AgentError> {
    let json = serde_json::to_value(reply).map_err(|_| AgentError::Encoding)?;
    let Some(blocks) = json["content"].as_array() else {
        return Ok((None, Vec::new()));
    };
    // Un appel illisible resterait sans résultat, et l'API refuserait la conversation.
    let orphans = blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|block| {
            Some(OrphanCall {
                id: block["id"].as_str()?.to_owned(),
                name: block["name"].as_str()?.to_owned(),
            })
        })
        .collect::<Option<Vec<OrphanCall>>>()
        .ok_or(AgentError::CorruptHistory)?;
    if orphans.is_empty() {
        return Ok((None, orphans));
    }
    let results = orphans
        .iter()
        .map(|orphan| {
            BetaToolResultBlockParam::new(&orphan.id)
                .content(INTERRUPTED_CALL)
                .is_error(true)
        })
        .collect();
    Ok((Some(tool_results_message(results)), orphans))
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
            .messages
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
    fn should_name_orphan_calls_when_previous_turn_crashed() {
        // Arrange
        let last = stored(&assistant_calling(&["toolu_1"]));

        // Act
        let repair = repair_messages(Some(&last)).expect("réparation calculée");

        // Assert
        let orphans: Vec<(&str, &str)> = repair
            .orphans
            .iter()
            .map(|orphan| (orphan.id.as_str(), orphan.name.as_str()))
            .collect();
        assert_eq!(orphans, [("toolu_1", "remember")]);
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
        assert!(repairs.messages.is_empty());
    }
}
