//! Réglages d'un profil : nom affiché, autonomie, capacités et budget.
//!
//! Ils sont protégés par le PIN (ADR-0007) : seul le profil déverrouillé les modifie.

use nexus_core::Profile;
use rusqlite::{OptionalExtension, TransactionBehavior, params};

use super::pin::UnlockedProfile;
use super::{ProfileRegistry, check_name_free};
use crate::convert::micro_usd_to_i64;
use crate::error::StorageError;

impl ProfileRegistry {
    /// Remplace les réglages du profil déverrouillé par ceux de `profile`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `profile` n'est pas le profil déverrouillé,
    /// [`StorageError::DisplayNameTaken`] si son nom se lit comme celui d'un autre profil,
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
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Le nom n'est vérifié que s'il change : deux profils créés avant la règle gardent le
        // droit de changer leurs autres réglages.
        let stored: Option<String> = transaction
            .query_row(
                "SELECT display_name FROM profiles WHERE id = ?1",
                [profile.id.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        if stored.as_deref() != Some(profile.display_name.as_str()) {
            check_name_free(&transaction, profile)?;
        }
        let changed = transaction.execute(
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
        transaction.commit()?;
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
    fn should_reject_rename_when_name_looks_like_another_profile() {
        // Arrange
        let mut registry = registry_with("melvyn");
        registry
            .create(&profile("maman"), crate::registry::tests::now())
            .expect("profil créé");
        let mut settings = profile("melvyn");
        settings.display_name = "maman".parse().expect("nom valide");

        // Act
        let result = registry.update_settings(&melvyn_unlocked(), &settings);

        // Assert
        assert!(matches!(result, Err(StorageError::DisplayNameTaken)));
    }

    #[test]
    fn should_update_settings_when_an_older_duplicate_name_exists() {
        // Arrange : doublon créé avant la règle, inséré directement.
        let mut registry = registry_with("melvyn");
        registry
            .connection
            .execute(
                "INSERT INTO profiles (id, display_name, autonomy, capabilities, \
                 monthly_budget_micros, created_at_ms) VALUES ('double', 'melvyn', 'cautious', 0, NULL, 0)",
                [],
            )
            .expect("doublon inséré");
        let mut settings = profile("melvyn");
        settings.autonomy = Autonomy::Free;

        // Act
        let result = registry.update_settings(&melvyn_unlocked(), &settings);

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn should_keep_own_name_when_settings_updated() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let mut settings = profile("melvyn");
        settings.display_name = "MELVYN".parse().expect("nom valide");

        // Act
        let result = registry.update_settings(&melvyn_unlocked(), &settings);

        // Assert
        assert!(result.is_ok());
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
