//! En-têtes beta envoyés avec chaque requête, réunis ici pour qu'aucun ne soit oublié.

use anthropic::types::beta::AnthropicBeta;

/// Fonctions beta utilisées par NEXUS.
pub(crate) fn betas() -> Vec<AnthropicBeta> {
    vec![
        // Repli côté serveur vers un autre modèle quand Opus 5.5 refuse (ADR-0005).
        AnthropicBeta::ServerSideFallback2026_07_01,
        // Contrôle de la vérification de l'historique de la réflexion (ADR-0011).
        AnthropicBeta::ThinkingBindingControls2026_08_01,
        // Compaction des longues conversations, qui peut conserver les derniers tours (ADR-0011).
        AnthropicBeta::Compact2026_09_04,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_declare_each_beta_once_when_listed() {
        // Arrange
        let betas = betas();

        // Act
        let mut names: Vec<String> = betas.iter().map(|beta| beta.as_str().to_owned()).collect();
        names.sort();
        names.dedup();

        // Assert
        assert_eq!(names.len(), betas.len());
    }
}
