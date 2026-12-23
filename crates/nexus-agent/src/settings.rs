//! Réglages du profil appliqués par l'agent : relus avant chaque requête et chaque appel
//! d'outil, pour qu'un changement de consentement ou de budget s'applique aussitôt.

use nexus_core::{Autonomy, CapabilitySet, MicroUsd, Profile};
use tokio::sync::watch;

/// Réglages du profil que l'agent applique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSettings {
    /// Budget mensuel, s'il est réglé (ADR-0012).
    pub monthly_budget: Option<MicroUsd>,
    /// Autonomie accordée à l'agent (ADR-0009).
    pub autonomy: Autonomy,
    /// Capacités consenties par le profil.
    pub capabilities: CapabilitySet,
}

impl TurnSettings {
    /// Réglages qui ne permettent rien : aucune capacité, un budget nul. L'agent les applique
    /// quand la session qui lui donnait les réglages est fermée.
    #[must_use]
    pub const fn closed() -> Self {
        Self {
            monthly_budget: Some(MicroUsd::from_micros(0)),
            autonomy: Autonomy::Cautious,
            capabilities: CapabilitySet::empty(),
        }
    }
}

/// Réglages à cet instant : la session peut les changer pendant un tour. Une session fermée ne permet
/// plus rien : le tour s'arrête à la vérification suivante.
pub(crate) fn current(settings: &watch::Receiver<TurnSettings>) -> TurnSettings {
    if settings.has_changed().is_err() {
        tracing::warn!("session fermée : réglages du profil retirés");
        return TurnSettings::closed();
    }
    *settings.borrow()
}

impl From<&Profile> for TurnSettings {
    fn from(profile: &Profile) -> Self {
        Self {
            monthly_budget: profile.monthly_budget,
            autonomy: profile.autonomy,
            capabilities: profile.capabilities,
        }
    }
}

#[cfg(test)]
mod tests {
    use nexus_core::Capability;

    use super::*;

    #[test]
    fn should_copy_profile_settings_when_built_from_profile() {
        // Arrange
        let profile = Profile {
            id: "melvyn".parse().expect("identifiant valide"),
            display_name: "Melvyn".parse().expect("nom valide"),
            autonomy: Autonomy::Free,
            capabilities: CapabilitySet::empty().with(Capability::Memory),
            monthly_budget: Some(MicroUsd::from_micros(5_000_000)),
        };

        // Act
        let settings = TurnSettings::from(&profile);

        // Assert
        assert_eq!(
            settings,
            TurnSettings {
                monthly_budget: Some(MicroUsd::from_micros(5_000_000)),
                autonomy: Autonomy::Free,
                capabilities: CapabilitySet::empty().with(Capability::Memory),
            }
        );
    }
}
