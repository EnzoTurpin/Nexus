//! Tarifs de l'API et coût d'une itération (ADR-0012).
//!
//! Tarifs publics par million de jetons, relevés le 2026-12-17. Un modèle inconnu, par exemple un
//! nouveau modèle de repli, est facturé au tarif connu le plus élevé : le budget n'est jamais
//! sous-estimé.

use nexus_core::MicroUsd;

/// Jetons consommés par une itération, par catégorie de prix.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TokenCounts {
    pub(crate) input: u64,
    pub(crate) cache_write_5m: u64,
    pub(crate) cache_write_1h: u64,
    pub(crate) cache_read: u64,
    pub(crate) output: u64,
}

/// Tarif d'un modèle, en micro-dollars par million de jetons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tariff {
    input: u64,
    cache_write_5m: u64,
    cache_write_1h: u64,
    cache_read: u64,
    output: u64,
}

const OPUS_5_5: Tariff = Tariff {
    input: 4_000_000,
    cache_write_5m: 5_000_000,
    cache_write_1h: 8_000_000,
    cache_read: 200_000,
    output: 20_000_000,
};

/// Claude Opus 5 et Opus 4.8, modèles de repli possibles.
const OPUS_5: Tariff = Tariff {
    input: 5_000_000,
    cache_write_5m: 6_250_000,
    cache_write_1h: 10_000_000,
    cache_read: 500_000,
    output: 25_000_000,
};

const SONNET_5_5: Tariff = Tariff {
    input: 2_000_000,
    cache_write_5m: 2_500_000,
    cache_write_1h: 4_000_000,
    cache_read: 100_000,
    output: 10_000_000,
};

/// Tarif connu le plus élevé, colonne par colonne.
const CONSERVATIVE: Tariff = OPUS_5;

const TOKENS_PER_MILLION: u128 = 1_000_000;

fn tariff(model: &str) -> Tariff {
    match model {
        "claude-opus-5-5" => OPUS_5_5,
        "claude-opus-5" | "claude-opus-4-8" => OPUS_5,
        "claude-sonnet-5-5" => SONNET_5_5,
        _ => {
            tracing::warn!(
                model,
                "modèle sans tarif connu : facturé au tarif le plus élevé"
            );
            CONSERVATIVE
        }
    }
}

/// Coût d'une itération de `model`, arrondi au micro-dollar supérieur.
pub(crate) fn cost(model: &str, counts: TokenCounts) -> MicroUsd {
    let tariff = tariff(model);
    let lines = [
        (counts.input, tariff.input),
        (counts.cache_write_5m, tariff.cache_write_5m),
        (counts.cache_write_1h, tariff.cache_write_1h),
        (counts.cache_read, tariff.cache_read),
        (counts.output, tariff.output),
    ];
    // En u128, chaque produit tient : u64 × u64 < 2^128, et cinq sommes ne débordent pas.
    let scaled: u128 = lines
        .iter()
        .map(|&(tokens, rate)| u128::from(tokens) * u128::from(rate))
        .sum();
    let micros = scaled.div_ceil(TOKENS_PER_MILLION);
    MicroUsd::from_micros(u64::try_from(micros).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLION: u64 = 1_000_000;

    fn dollars(amount: u64) -> MicroUsd {
        MicroUsd::from_micros(amount * MILLION)
    }

    #[test]
    fn should_cost_four_dollars_when_one_million_input_tokens_on_opus_5_5() {
        // Arrange
        let counts = TokenCounts {
            input: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, dollars(4));
    }

    #[test]
    fn should_cost_twenty_dollars_when_one_million_output_tokens_on_opus_5_5() {
        // Arrange
        let counts = TokenCounts {
            output: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, dollars(20));
    }

    #[test]
    fn should_price_cache_read_at_twenty_cents_when_opus_5_5() {
        // Arrange
        let counts = TokenCounts {
            cache_read: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, MicroUsd::from_micros(200_000));
    }

    #[test]
    fn should_price_one_hour_cache_write_at_eight_dollars_when_opus_5_5() {
        // Arrange
        let counts = TokenCounts {
            cache_write_1h: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, dollars(8));
    }

    #[test]
    fn should_price_five_minute_cache_write_at_five_dollars_when_opus_5_5() {
        // Arrange
        let counts = TokenCounts {
            cache_write_5m: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, dollars(5));
    }

    #[test]
    fn should_round_up_when_cost_is_fractional() {
        // Arrange : un jeton d'entrée coûte 4 µ$ ; un jeton de lecture du cache, 0,2 µ$.
        let counts = TokenCounts {
            cache_read: 1,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, MicroUsd::from_micros(1));
    }

    #[test]
    fn should_price_sonnet_fallback_at_its_own_tariff_when_sonnet_5_5() {
        // Arrange
        let counts = TokenCounts {
            output: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-sonnet-5-5", counts);

        // Assert
        assert_eq!(total, dollars(10));
    }

    #[test]
    fn should_use_conservative_tariff_when_model_is_unknown() {
        // Arrange
        let counts = TokenCounts {
            output: MILLION,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-futur-9", counts);

        // Assert
        assert_eq!(total, dollars(25));
    }

    #[test]
    fn should_not_overflow_when_counts_are_huge() {
        // Arrange
        let counts = TokenCounts {
            output: u64::MAX,
            input: u64::MAX,
            ..TokenCounts::default()
        };

        // Act
        let total = cost("claude-opus-5-5", counts);

        // Assert
        assert_eq!(total, MicroUsd::from_micros(u64::MAX));
    }
}
