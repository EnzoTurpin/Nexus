//! Consommation d'une réponse, convertie en lignes de coût (ADR-0012).
//!
//! `usage.iterations` est le relevé facturé tentative par tentative : un repli de modèle ou une
//! compaction y ajoute une entrée, que le premier niveau de `usage` ne compte pas. Chaque
//! itération devient une ligne, au tarif de son propre modèle.

use anthropic::types::beta::messages::{
    BetaCacheCreation, BetaContentBlock, BetaDocumentBlockSource, BetaIterationsUsageItem,
    BetaServerToolUseBlockName, BetaUsage, BetaWebFetchToolResultBlockContent,
};
use anthropic::types::messages::Model;
use nexus_storage::UsageRecord;
use serde_json::Value;

use crate::client::Partial;
use crate::error::AgentError;
use crate::pricing::{TokenCounts, cost, web_search_cost};

/// Caractères par jeton retenus pour une estimation. Un jeton compte en moyenne plus de trois
/// caractères : l'estimation surévalue le coût plutôt que de le sous-évaluer.
const CHARS_PER_TOKEN: usize = 3;

/// Jetons d'une image, au plus : l'API réduit celles qui en demandent davantage.
pub(crate) const MAX_IMAGE_TOKENS: u16 = 4_784;

/// Jetons comptés au plus pour un résultat web reçu : son contenu chiffré est bien plus long que ce que
/// le modèle lit.
const MAX_WEB_RESULT_TOKENS: i64 = 40_000;
/// Jetons comptés au plus pour un PDF, que rien d'autre ne limite que la mémoire du modèle.
const MAX_PDF_TOKENS: i64 = 1_000_000;

/// Nom enregistré pour une itération dont le SDK ne connaît pas le type.
const UNKNOWN_MODEL: &str = "inconnu";

/// Nom enregistré pour les recherches sur le web, facturées à l'unité.
const WEB_SEARCH: &str = "web_search";

/// Compteurs bruts d'une itération, tels que l'API les envoie.
struct RawCounts<'a> {
    input: i64,
    cache_creation: Option<&'a BetaCacheCreation>,
    cache_creation_total: i64,
    cache_read: i64,
    output: i64,
}

/// Lignes de coût d'une réponse. `default_model` désigne le modèle d'une itération qui n'indique
/// pas le sien ; `served_model` celui de la réponse, quand elle n'a pas d'itérations.
pub(crate) fn usage_records(
    usage: &BetaUsage,
    default_model: &str,
    served_model: &str,
) -> Result<Vec<UsageRecord>, AgentError> {
    let searches = usage
        .server_tool_use
        .as_ref()
        .map_or(0, |tools| tools.web_search_requests);
    let mut records = match usage.iterations.as_deref() {
        Some(iterations) if !iterations.is_empty() => iterations
            .iter()
            .map(|iteration| iteration_record(iteration, default_model))
            .collect::<Result<Vec<_>, _>>()?,
        _ => vec![record(served_model, &top_level(usage))?],
    };
    records.extend(search_record(tokens(searches)?));
    Ok(records)
}

/// Ligne de coût de `count` recherches sur le web, s'il y en a.
fn search_record(count: u64) -> Option<UsageRecord> {
    (count > 0).then(|| UsageRecord {
        model: WEB_SEARCH.to_owned(),
        input_tokens: 0,
        cache_write_tokens: 0,
        cache_read_tokens: 0,
        output_tokens: 0,
        cost: web_search_cost(count),
    })
}

/// Lignes de coût estimées d'une réponse interrompue (ADR-0012).
///
/// Le nombre de jetons de sortie n'arrive qu'avec la fin de la réponse : il est estimé d'après le
/// contenu déjà reçu. Sans réponse commencée, l'entrée est estimée d'après la taille de la
/// requête à `model`, si elle a pu partir. Une recherche commencée est comptée, même si son total
/// n'est pas arrivé.
pub(crate) fn estimated_records(
    partial: &Partial,
    model: &Model,
) -> Result<Vec<UsageRecord>, AgentError> {
    if let Some(message) = &partial.message {
        // Le résultat d'un outil web est lu par le modèle, pas écrit : il compte en entrée.
        let (web, written): (Vec<_>, Vec<_>) = message.content.iter().partition(|block| {
            matches!(
                block,
                BetaContentBlock::WebSearchToolResult(_) | BetaContentBlock::WebFetchToolResult(_)
            )
        });
        let mut usage = message.usage.clone();
        usage.output_tokens = usage.output_tokens.max(estimated_json_tokens(&written)?);
        for result in web {
            usage.input_tokens += estimated_json_tokens(result)?.min(max_result_tokens(result));
        }
        let mut records = usage_records(&usage, model.as_str(), message.model.as_str())?;
        if records.iter().all(|record| record.model != WEB_SEARCH) {
            let started = message
                .content
                .iter()
                .filter(|block| {
                    matches!(block, BetaContentBlock::ServerToolUse(call)
                        if call.name == BetaServerToolUseBlockName::WebSearch)
                })
                .count();
            records.extend(search_record(u64::try_from(started).unwrap_or(u64::MAX)));
        }
        return Ok(records);
    }
    let Some(request_chars) = partial.request_chars else {
        return Ok(Vec::new());
    };
    let input = i64::try_from(request_chars.div_ceil(CHARS_PER_TOKEN))
        .map_err(|_| AgentError::InvalidResponse)?;
    let counts = RawCounts {
        input,
        cache_creation: None,
        cache_creation_total: 0,
        cache_read: 0,
        output: 0,
    };
    Ok(vec![record(model.as_str(), &counts)?])
}

/// Caractères de la requête `params`, pour estimer son entrée. Une image se paie à sa taille : le texte
/// qui l'encode, cent fois plus long, n'est pas compté.
pub(crate) fn estimated_chars(params: &impl serde::Serialize) -> Result<usize, AgentError> {
    let mut request = serde_json::to_value(params).map_err(|_| AgentError::Encoding)?;
    let images = remove_images(&mut request);
    let image_chars = usize::from(MAX_IMAGE_TOKENS) * CHARS_PER_TOKEN;
    Ok(request.to_string().chars().count() + images * image_chars)
}

/// Retire les images de `value` et en rend le nombre.
fn remove_images(value: &mut Value) -> usize {
    if value["type"] == "image" {
        *value = Value::Null;
        return 1;
    }
    match value {
        Value::Array(items) => items.iter_mut().map(remove_images).sum(),
        Value::Object(fields) => fields.values_mut().map(remove_images).sum(),
        _ => 0,
    }
}

fn max_result_tokens(result: &BetaContentBlock) -> i64 {
    if let BetaContentBlock::WebFetchToolResult(fetched) = result
        && let BetaWebFetchToolResultBlockContent::Result(page) = &fetched.content
        && matches!(page.content.source, BetaDocumentBlockSource::Base64(_))
    {
        return MAX_PDF_TOKENS;
    }
    MAX_WEB_RESULT_TOKENS
}

fn estimated_json_tokens(content: &impl serde::Serialize) -> Result<i64, AgentError> {
    let text = serde_json::to_string(content).map_err(|_| AgentError::Encoding)?;
    i64::try_from(text.chars().count().div_ceil(CHARS_PER_TOKEN))
        .map_err(|_| AgentError::InvalidResponse)
}

fn top_level(usage: &BetaUsage) -> RawCounts<'_> {
    RawCounts {
        input: usage.input_tokens,
        cache_creation: usage.cache_creation.as_ref(),
        cache_creation_total: usage.cache_creation_input_tokens.unwrap_or(0),
        cache_read: usage.cache_read_input_tokens.unwrap_or(0),
        output: usage.output_tokens,
    }
}

macro_rules! raw_counts {
    ($usage:expr) => {
        RawCounts {
            input: $usage.input_tokens,
            cache_creation: $usage.cache_creation.as_ref(),
            cache_creation_total: $usage.cache_creation_input_tokens,
            cache_read: $usage.cache_read_input_tokens,
            output: $usage.output_tokens,
        }
    };
}

fn iteration_record(
    iteration: &BetaIterationsUsageItem,
    default_model: &str,
) -> Result<UsageRecord, AgentError> {
    match iteration {
        BetaIterationsUsageItem::Message(usage) => {
            let model = usage
                .model
                .as_ref()
                .map_or(default_model, |model| model.as_str());
            record(model, &raw_counts!(usage))
        }
        BetaIterationsUsageItem::Compaction(usage) => record(default_model, &raw_counts!(usage)),
        BetaIterationsUsageItem::AdvisorMessage(usage) => {
            record(usage.model.as_str(), &raw_counts!(usage))
        }
        BetaIterationsUsageItem::FallbackMessage(usage) => {
            record(usage.model.as_str(), &raw_counts!(usage))
        }
        other => {
            tracing::warn!(
                kind = other.kind(),
                "itération de type inconnu : tarif prudent"
            );
            unknown_record(&serde_json::to_value(other).map_err(|_| AgentError::InvalidResponse)?)
        }
    }
}

/// Itération d'un type que le SDK ignore : ses compteurs sont lus dans le JSON, au tarif prudent.
fn unknown_record(json: &Value) -> Result<UsageRecord, AgentError> {
    const FIELDS: [&str; 4] = [
        "input_tokens",
        "output_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
    ];
    if !FIELDS
        .iter()
        .any(|name| json.get(name).is_some_and(Value::is_i64))
    {
        tracing::warn!("itération sans compteur lisible : son coût n'est pas connu");
    }
    // Un compteur absent compte pour zéro ; l'avertissement ci-dessus signale le cas extrême.
    let field = |name: &str| json.get(name).and_then(Value::as_i64).unwrap_or(0);
    record(
        UNKNOWN_MODEL,
        &RawCounts {
            input: field("input_tokens"),
            cache_creation: None,
            cache_creation_total: field("cache_creation_input_tokens"),
            cache_read: field("cache_read_input_tokens"),
            output: field("output_tokens"),
        },
    )
}

fn record(model: &str, raw: &RawCounts<'_>) -> Result<UsageRecord, AgentError> {
    let (write_5m, write_1h) = match raw.cache_creation {
        Some(split) => (
            tokens(split.ephemeral_5m_input_tokens)?,
            tokens(split.ephemeral_1h_input_tokens)?,
        ),
        None => (tokens(raw.cache_creation_total)?, 0),
    };
    let counts = TokenCounts {
        input: tokens(raw.input)?,
        cache_write_5m: write_5m,
        cache_write_1h: write_1h,
        cache_read: tokens(raw.cache_read)?,
        output: tokens(raw.output)?,
    };
    Ok(UsageRecord {
        model: model.to_owned(),
        input_tokens: counts.input,
        cache_write_tokens: write_5m.saturating_add(write_1h),
        cache_read_tokens: counts.cache_read,
        output_tokens: counts.output,
        cost: cost(model, counts),
    })
}

fn tokens(count: i64) -> Result<u64, AgentError> {
    u64::try_from(count).map_err(|_| AgentError::InvalidResponse)
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
