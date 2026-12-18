//! Consommation d'une réponse, convertie en lignes de coût (ADR-0012).
//!
//! `usage.iterations` est le relevé facturé tentative par tentative : un repli de modèle ou une
//! compaction y ajoute une entrée, que le premier niveau de `usage` ne compte pas. Chaque
//! itération devient une ligne, au tarif de son propre modèle.

use anthropic::types::beta::messages::{BetaCacheCreation, BetaIterationsUsageItem, BetaUsage};
use nexus_storage::UsageRecord;
use serde_json::Value;

use crate::client::Partial;
use crate::error::AgentError;
use crate::model::MODEL;
use crate::pricing::{TokenCounts, cost};

/// Caractères par jeton retenus pour une estimation. Un jeton compte en moyenne plus de trois
/// caractères : l'estimation surévalue le coût plutôt que de le sous-évaluer.
const CHARS_PER_TOKEN: usize = 3;

/// Nom enregistré pour une itération dont le SDK ne connaît pas le type.
const UNKNOWN_MODEL: &str = "inconnu";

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
    match usage.iterations.as_deref() {
        Some(iterations) if !iterations.is_empty() => iterations
            .iter()
            .map(|iteration| iteration_record(iteration, default_model))
            .collect(),
        _ => Ok(vec![record(served_model, &top_level(usage))?]),
    }
}

/// Lignes de coût estimées d'une réponse interrompue (ADR-0012).
///
/// Le nombre de jetons de sortie n'arrive qu'avec la fin de la réponse : il est estimé d'après le
/// contenu déjà reçu. Sans réponse commencée, l'entrée est estimée d'après la taille de la
/// requête, si elle a pu partir.
pub(crate) fn estimated_records(partial: &Partial) -> Result<Vec<UsageRecord>, AgentError> {
    if let Some(message) = &partial.message {
        let content = serde_json::to_string(&message.content).map_err(|_| AgentError::Encoding)?;
        let mut usage = message.usage.clone();
        usage.output_tokens = usage.output_tokens.max(estimated_tokens(&content)?);
        return usage_records(&usage, MODEL.as_str(), message.model.as_str());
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
    Ok(vec![record(MODEL.as_str(), &counts)?])
}

fn estimated_tokens(text: &str) -> Result<i64, AgentError> {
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
mod tests {
    use nexus_core::MicroUsd;
    use serde_json::json;

    use super::*;

    const OPUS: &str = "claude-opus-5-5";

    fn usage(value: Value) -> BetaUsage {
        serde_json::from_value(value).expect("usage valide")
    }

    #[test]
    fn should_record_single_line_when_usage_has_no_iterations() {
        // Arrange
        let usage = usage(json!({ "input_tokens": 1_000_000, "output_tokens": 0 }));

        // Act
        let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

        // Assert
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].cost, MicroUsd::from_micros(4_000_000));
    }

    #[test]
    fn should_record_one_line_per_iteration_when_turn_fell_back() {
        // Arrange
        let usage = usage(json!({
            "input_tokens": 10, "output_tokens": 10,
            "iterations": [
                { "type": "message", "model": OPUS, "input_tokens": 10, "output_tokens": 5,
                  "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
                { "type": "fallback_message", "model": "claude-opus-5", "input_tokens": 10,
                  "output_tokens": 10, "cache_creation_input_tokens": 0,
                  "cache_read_input_tokens": 0 }
            ]
        }));

        // Act
        let records = usage_records(&usage, OPUS, "claude-opus-5").expect("coût calculé");

        // Assert
        let models: Vec<&str> = records.iter().map(|record| record.model.as_str()).collect();
        assert_eq!(models, [OPUS, "claude-opus-5"]);
    }

    #[test]
    fn should_bill_fallback_iteration_at_its_model_tariff_when_fallback_served() {
        // Arrange
        let usage = usage(json!({
            "input_tokens": 0, "output_tokens": 1_000_000,
            "iterations": [
                { "type": "fallback_message", "model": "claude-sonnet-5-5", "input_tokens": 0,
                  "output_tokens": 1_000_000, "cache_creation_input_tokens": 0,
                  "cache_read_input_tokens": 0 }
            ]
        }));

        // Act
        let records = usage_records(&usage, OPUS, "claude-sonnet-5-5").expect("coût calculé");

        // Assert
        assert_eq!(records[0].cost, MicroUsd::from_micros(10_000_000));
    }

    #[test]
    fn should_include_compaction_iteration_when_present() {
        // Arrange
        let usage = usage(json!({
            "input_tokens": 0, "output_tokens": 0,
            "iterations": [
                { "type": "compaction", "input_tokens": 1_000_000, "output_tokens": 0,
                  "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
                { "type": "message", "input_tokens": 0, "output_tokens": 0,
                  "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            ]
        }));

        // Act
        let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

        // Assert
        assert_eq!(records[0].cost, MicroUsd::from_micros(4_000_000));
    }

    #[test]
    fn should_use_default_model_when_iteration_has_no_model() {
        // Arrange
        let usage = usage(json!({
            "input_tokens": 0, "output_tokens": 0,
            "iterations": [
                { "type": "message", "input_tokens": 1, "output_tokens": 1,
                  "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            ]
        }));

        // Act
        let records = usage_records(&usage, OPUS, "claude-opus-5").expect("coût calculé");

        // Assert
        assert_eq!(records[0].model, OPUS);
    }

    #[test]
    fn should_split_cache_writes_by_ttl_when_breakdown_present() {
        // Arrange : 1 M jetons écrits pour 1 h, au tarif de 8 $.
        let usage = usage(json!({
            "input_tokens": 0, "output_tokens": 0,
            "cache_creation_input_tokens": 1_000_000,
            "cache_creation": { "ephemeral_5m_input_tokens": 0,
                                "ephemeral_1h_input_tokens": 1_000_000 }
        }));

        // Act
        let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

        // Assert
        assert_eq!(records[0].cost, MicroUsd::from_micros(8_000_000));
    }

    #[test]
    fn should_bill_cache_writes_at_five_minutes_when_breakdown_absent() {
        // Arrange
        let usage = usage(json!({
            "input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 1_000_000
        }));

        // Act
        let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

        // Assert
        assert_eq!(records[0].cost, MicroUsd::from_micros(5_000_000));
    }

    fn partial_reply(content: Value, output_tokens: i64) -> Partial {
        let message = serde_json::from_value(json!({
            "id": "msg_test", "type": "message", "role": "assistant", "model": OPUS,
            "content": content, "stop_reason": null, "stop_sequence": null,
            "usage": { "input_tokens": 0, "output_tokens": output_tokens }
        }))
        .expect("message valide");
        Partial {
            message: Some(Box::new(message)),
            request_chars: None,
        }
    }

    fn total_output(records: &[UsageRecord]) -> u64 {
        records.iter().map(|record| record.output_tokens).sum()
    }

    #[test]
    fn should_estimate_output_from_received_content_when_reply_interrupted() {
        // Arrange : le contenu sérialisé fait bien plus de 3 caractères par jeton annoncé.
        let text = "a".repeat(3_000);
        let partial = partial_reply(json!([{ "type": "text", "text": text }]), 1);

        // Act
        let records = estimated_records(&partial).expect("coût estimé");

        // Assert
        assert!(total_output(&records) >= 1_000);
    }

    #[test]
    fn should_keep_reported_output_when_larger_than_estimate() {
        // Arrange
        let partial = partial_reply(json!([]), 50_000);

        // Act
        let records = estimated_records(&partial).expect("coût estimé");

        // Assert
        assert_eq!(total_output(&records), 50_000);
    }

    #[test]
    fn should_estimate_input_from_request_size_when_no_reply_received() {
        // Arrange : 3 000 caractères, soit 1 000 jetons à 4 $ par million.
        let partial = Partial {
            message: None,
            request_chars: Some(3_000),
        };

        // Act
        let records = estimated_records(&partial).expect("coût estimé");

        // Assert
        assert_eq!(records[0].cost, MicroUsd::from_micros(4_000));
    }

    #[test]
    fn should_record_nothing_when_request_never_left() {
        // Arrange
        let partial = Partial::default();

        // Act
        let records = estimated_records(&partial).expect("coût estimé");

        // Assert
        assert!(records.is_empty());
    }

    #[test]
    fn should_fail_when_token_count_is_negative() {
        // Arrange
        let usage = usage(json!({ "input_tokens": -1, "output_tokens": 0 }));

        // Act
        let result = usage_records(&usage, OPUS, OPUS);

        // Assert
        assert!(matches!(result, Err(AgentError::InvalidResponse)));
    }
}
