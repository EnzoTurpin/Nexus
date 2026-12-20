//! Compaction des longues conversations (ADR-0011) : quand la résumer, où couper, et quoi
//! enregistrer.
//!
//! L'API résume les messages envoyés et renvoie un bloc `compaction` signé. Les derniers tours
//! restent tels quels après le résumé : leur réflexion reste valide, puisque le préfixe qui les
//! précède dans la requête suivante est celui que l'API a résumé.

use anthropic::types::beta::messages::{
    BetaContentBlock, BetaMessage, BetaStopReason, BetaSummarizeCompaction, BetaUsage,
    MessageCreateParams,
};
use nexus_storage::{MessageKind, NewCompaction, RequestContext, Role, Seq, StoredMessage};
use serde_json::Value;

use crate::error::AgentError;
use crate::history::encode;
use crate::request::{base_request, decode_all};

/// Taille de contexte au-delà de laquelle la conversation est résumée après le tour.
pub(crate) const COMPACT_AT_INPUT_TOKENS: u64 = 200_000;

/// Nombre de tours conservés tels quels après le résumé, quand la coupure le permet.
pub(crate) const KEEP_TURNS: usize = 2;

/// Consigne de résumé, à la place de celle du serveur.
const COMPACTION_INSTRUCTIONS: &str = "Résume en français la conversation qui précède, pour \
qu'elle puisse continuer sans elle. Garde les demandes de la famille, les décisions prises, les \
faits utiles, les tâches en cours et les résultats d'outils qui comptent encore. N'appelle aucun \
outil.";

/// Taille du contexte d'une réponse : tout ce qui a été lu, en cache ou non, et ce qui a été écrit.
pub(crate) fn context_tokens(usage: &BetaUsage) -> u64 {
    let counts = [
        usage.input_tokens,
        usage.cache_creation_input_tokens.unwrap_or_default(),
        usage.cache_read_input_tokens.unwrap_or_default(),
        usage.output_tokens,
    ];
    counts
        .into_iter()
        .map(|count| u64::try_from(count).unwrap_or_default())
        .sum()
}

/// Où couper la conversation : les messages résumés, puis ceux qui restent tels quels.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// Les `summarized` premiers messages du contexte sont résumés ; `first_kept` est le rang du
    /// premier message conservé.
    Keep { summarized: usize, first_kept: Seq },
    /// Toute la conversation est résumée.
    Full,
}

/// Coupure qui conserve les `keep_turns` derniers tours, ou moins si l'API la refuserait.
///
/// Un tour commence par le message de l'utilisateur suivi de celui de la date. L'API exige que le
/// message résumé juste avant soit une réponse de Claude sans appel d'outil : une coupure qui ne
/// le permet pas est remplacée par une coupure plus récente, puis par un résumé complet.
pub(crate) fn cut_point(messages: &[StoredMessage], keep_turns: usize) -> Cut {
    let starts: Vec<usize> = (1..messages.len())
        .filter(|&index| is_turn_start(messages, index))
        .collect();
    (1..=keep_turns)
        .rev()
        .filter_map(|kept| {
            starts
                .len()
                .checked_sub(kept)
                .map(|position| starts[position])
        })
        .find(|&index| can_cut_before(messages, index))
        .map_or(Cut::Full, |index| Cut::Keep {
            summarized: index,
            first_kept: messages[index].seq,
        })
}

fn is_turn_start(messages: &[StoredMessage], index: usize) -> bool {
    let is_user = |message: &StoredMessage| {
        message.kind == MessageKind::Message && message.role == Role::User
    };
    messages.get(index).is_some_and(is_user)
        && messages
            .get(index + 1)
            .is_some_and(|next| next.role == Role::System)
}

/// Vrai quand le message qui précède `index` est une réponse de Claude sans appel d'outil, et
/// qu'au moins un message ordinaire serait résumé.
fn can_cut_before(messages: &[StoredMessage], index: usize) -> bool {
    let Some(previous) = index.checked_sub(1).and_then(|last| messages.get(last)) else {
        return false;
    };
    previous.kind == MessageKind::Message
        && previous.role == Role::Assistant
        && !calls_tool(&previous.body)
}

fn calls_tool(body: &str) -> bool {
    serde_json::from_str::<Value>(body).map_or(true, |json| {
        json["content"].as_array().is_some_and(|blocks| {
            blocks
                .iter()
                .any(|block| block["type"].as_str() == Some("tool_use"))
        })
    })
}

/// Requête qui résume les `summarized` premiers messages du contexte, sans repli de modèle : un
/// autre modèle ne pourrait pas relire la réflexion des tours conservés (ADR-0011).
pub(crate) fn build_compaction_request(
    context: &RequestContext,
    summarized: usize,
) -> Result<MessageCreateParams, AgentError> {
    let sent = context
        .messages
        .get(..summarized)
        .ok_or(AgentError::CorruptHistory)?;
    let instructions = BetaSummarizeCompaction::new().instructions(COMPACTION_INSTRUCTIONS);
    Ok(base_request(decode_all(sent)?, &context.configuration)?.compaction(instructions))
}

/// Résumé à enregistrer, si la réponse en contient un. L'API répond sans résumé, avec un succès,
/// quand elle s'arrête pour une autre raison (refus, longueur maximale…).
pub(crate) fn summary(
    message: &BetaMessage,
    first_kept: Option<Seq>,
) -> Result<Option<NewCompaction>, AgentError> {
    if message.stop_reason != Some(BetaStopReason::Compaction) {
        return Ok(None);
    }
    let text = message.content.iter().find_map(|block| match block {
        BetaContentBlock::Compaction(compaction) => compaction.content.clone(),
        _ => None,
    });
    let Some(text) = text else {
        return Ok(None);
    };
    let stored = encode(&message.clone().into())?;
    Ok(Some(NewCompaction {
        body: stored.body,
        search_text: text,
        first_kept,
    }))
}
