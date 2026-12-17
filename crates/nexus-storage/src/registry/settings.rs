//! Réglages d'un profil : nom affiché, autonomie, capacités et budget.
//!
//! Ils sont protégés par le PIN (ADR-0007) : seul le profil déverrouillé les modifie.

use nexus_core::Profile;
use rusqlite::params;

use super::ProfileRegistry;
use super::pin::UnlockedProfile;
use crate::convert::micro_usd_to_i64;
use crate::error::StorageError;

impl ProfileRegistry {
    /// Remplace les réglages du profil déverrouillé par ceux de `profile`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `profile` n'est pas le profil déverrouillé,
    /// [`StorageError::ProfileNotFound`] s'il n'existe plus.
    pub fn update_settings(
        &mut self,
        unlocked: &UnlockedProfile,
        profile: &Profile,
    ) -> Result<(), StorageError> {
        if &profile.id != unlocked.id() {
            return Err(StorageError::ProfileMismatch);
        }
        let budget = profile.monthly_budget.map(micro_usd_to_i64).transpose()?;
        let changed = self.connection.execute(
            "UPDATE profiles SET display_name = ?2, autonomy = ?3, capabilities = ?4, \
             monthly_budget_micros = ?5 WHERE id = ?1",
            params![
                profile.id.as_str(),
                profile.display_name.as_str(),
                profile.autonomy.as_str(),
                profile.capabilities.bits(),
                budget,
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::ProfileNotFound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use nexus_core::{Autonomy, Capability, MicroUsd};

    use super::*;
    use crate::registry::tests::{melvyn, profile, registry_with};

    fn melvyn_unlocked() -> UnlockedProfile {
        UnlockedProfile::for_tests(melvyn())
    }

    fn reread(registry: &ProfileRegistry) -> Profile {
        registry.get(&melvyn()).expect("profil relu")
    }

    #[test]
    fn should_persist_autonomy_when_settings_updated() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let mut settings = profile("melvyn");
        settings.autonomy = Autonomy::Free;

        // Act
        registry
            .update_settings(&melvyn_unlocked(), &settings)
            .expect("réglages écrits");

        // Assert
        assert_eq!(reread(&registry).autonomy, Autonomy::Free);
    }

    #[test]
    fn should_persist_capabilities_when_settings_updated() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let mut settings = profile("melvyn");
        settings.capabilities = settings.capabilities.with(Capability::Screen);

        // Act
        registry
            .update_settings(&melvyn_unlocked(), &settings)
            .expect("réglages écrits");

        // Assert
        assert!(reread(&registry).capabilities.contains(Capability::Screen));
    }

    #[test]
    fn should_persist_budget_when_settings_updated() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let mut settings = profile("melvyn");
        settings.monthly_budget = Some(MicroUsd::from_whole_dollars(15));

        // Act
        registry
            .update_settings(&melvyn_unlocked(), &settings)
            .expect("réglages écrits");

        // Assert
        assert_eq!(reread(&registry).monthly_budget, settings.monthly_budget);
    }

    #[test]
    fn should_clear_budget_when_set_to_none() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let mut settings = profile("melvyn");
        settings.monthly_budget = Some(MicroUsd::from_whole_dollars(15));
        registry
            .update_settings(&melvyn_unlocked(), &settings)
            .expect("budget posé");
        settings.monthly_budget = None;

        // Act
        registry
            .update_settings(&melvyn_unlocked(), &settings)
            .expect("budget retiré");

        // Assert
        assert_eq!(reread(&registry).monthly_budget, None);
    }

    #[test]
    fn should_reject_settings_when_profile_is_not_the_unlocked_one() {
        // Arrange
        let mut registry = registry_with("melvyn");

        // Act
        let result = registry.update_settings(&melvyn_unlocked(), &profile("maman"));

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileMismatch)));
    }

    #[test]
    fn should_return_not_found_when_updating_missing_profile() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.update_settings(&melvyn_unlocked(), &profile("melvyn"));

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
