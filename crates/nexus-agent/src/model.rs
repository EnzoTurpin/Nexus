//! Réglages fixes des requêtes (ADR-0005).

use anthropic::types::beta::messages::BetaEffortLevel;
use anthropic::types::messages::Model;

/// Modèle principal : Claude Opus 5.5.
pub(crate) const MODEL: Model = Model::ClaudeOpus5_5;

/// Effort des requêtes. La montée d'effort pendant un tour avec outils viendra avec les outils.
pub(crate) const EFFORT: BetaEffortLevel = BetaEffortLevel::Low;

/// Longueur maximale d'une réponse, en jetons. Les réponses arrivent en continu : une limite
/// haute ne fait pas expirer la requête.
pub(crate) const MAX_TOKENS: i64 = 32_000;
