//! Vérification du PIN d'un profil (ADR-0007, ADR-0013), avec verrouillage.
//!
//! Une vérification réussie rend un [`UnlockedProfile`], la seule preuve qui ouvre la base du
//! profil ou modifie ses réglages et son PIN : le compilateur refuse l'appel qui l'oublie.
//! Le PIN en clair ne traverse que [`ProfileRegistry::verify_pin`] et
//! [`ProfileRegistry::set_pin`] ; seul son hash Argon2id est stocké.

use jiff::{SignedDuration, Timestamp};
use nexus_core::{PinAttempt, ProfileId, pin_attempt};
use rusqlite::TransactionBehavior;

use super::ProfileRegistry;
use super::pin_failures::{attempt, clamp_to_now, read_pin_state};
use crate::error::StorageError;

/// Preuve qu'un profil vient d'être déverrouillé, par son PIN ou faute de PIN.
///
/// Seul [`ProfileRegistry::verify_pin`] la fabrique.
#[derive(Debug, PartialEq, Eq)]
pub struct UnlockedProfile {
    id: ProfileId,
}

impl UnlockedProfile {
    pub(super) const fn new(id: ProfileId) -> Self {
        Self { id }
    }

    /// Profil déverrouillé.
    #[must_use]
    pub const fn id(&self) -> &ProfileId {
        &self.id
    }

    #[cfg(test)]
    pub(crate) const fn for_tests(id: ProfileId) -> Self {
        Self { id }
    }
}

/// Résultat d'une vérification de PIN.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum PinCheck {
    /// PIN correct, ou profil sans PIN.
    Unlocked(UnlockedProfile),
    /// PIN faux ou mal formé : l'échec est compté.
    Rejected,
    /// Trop d'échecs récents : aucun essai avant la fin de ce délai, et rien n'est compté.
    LockedFor(SignedDuration),
}

impl ProfileRegistry {
    /// Vérifie un PIN, en tenant compte du verrouillage après des échecs répétés.
    ///
    /// Un profil sans PIN se déverrouille quel que soit `pin`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas,
    /// [`StorageError::CorruptValue`] si le hash stocké est illisible.
    pub fn verify_pin(
        &mut self,
        id: &ProfileId,
        pin: &str,
        now: Timestamp,
    ) -> Result<PinCheck, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = read_pin_state(&transaction, id)?;
        let Some(hash) = state.hash else {
            return Ok(PinCheck::Unlocked(UnlockedProfile::new(id.clone())));
        };
        let failures = clamp_to_now(&transaction, id, state.failures, now)?;
        let check = match pin_attempt(failures, now) {
            PinAttempt::LockedFor(delay) => PinCheck::LockedFor(delay),
            PinAttempt::Allowed => attempt(&transaction, id, pin, &hash, failures, now)?,
        };
        transaction.commit()?;
        Ok(check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{
        PIN, melvyn, now, registry_with, registry_with_pin, seed_failures, stored_failures,
    };

    fn verify(registry: &mut ProfileRegistry, pin: &str, at: Timestamp) -> PinCheck {
        registry
            .verify_pin(&melvyn(), pin, at)
            .expect("PIN vérifié")
    }

    fn unlocked() -> PinCheck {
        PinCheck::Unlocked(UnlockedProfile::for_tests(melvyn()))
    }

    #[test]
    fn should_unlock_when_pin_correct() {
        // Arrange
        let mut registry = registry_with_pin();

        // Act
        let check = verify(&mut registry, PIN, now());

        // Assert
        assert_eq!(check, unlocked());
    }

    #[test]
    fn should_reject_when_pin_wrong() {
        // Arrange
        let mut registry = registry_with_pin();

        // Act
        let check = verify(&mut registry, "0000", now());

        // Assert
        assert_eq!(check, PinCheck::Rejected);
    }

    #[test]
    fn should_count_failure_when_pin_wrong() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 2, now());

        // Act
        let _rejected = verify(&mut registry, "0000", now());

        // Assert
        assert_eq!(stored_failures(&registry), 3);
    }

    #[test]
    fn should_count_failure_when_pin_malformed() {
        // Arrange
        let mut registry = registry_with_pin();

        // Act
        let _rejected = verify(&mut registry, "pas un PIN", now());

        // Assert
        assert_eq!(stored_failures(&registry), 1);
    }

    #[test]
    fn should_reset_failures_when_pin_correct() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 2, now());

        // Act
        let _unlocked = verify(&mut registry, PIN, now());

        // Assert
        assert_eq!(stored_failures(&registry), 0);
    }

    #[test]
    fn should_lock_when_fifth_consecutive_failure() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 4, now());
        let _rejected = verify(&mut registry, "0000", now());

        // Act
        let check = verify(&mut registry, PIN, now());

        // Assert
        assert_eq!(check, PinCheck::LockedFor(SignedDuration::from_secs(30)));
    }

    #[test]
    fn should_not_count_failure_when_locked() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 5, now());

        // Act
        let _locked = verify(&mut registry, "0000", now());

        // Assert
        assert_eq!(stored_failures(&registry), 5);
    }

    #[test]
    fn should_unlock_when_lock_delay_elapsed() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 5, now());
        let later = now() + SignedDuration::from_secs(31);

        // Act
        let check = verify(&mut registry, PIN, later);

        // Assert
        assert_eq!(check, unlocked());
    }

    #[test]
    fn should_restart_delay_from_now_when_last_failure_in_future() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 5, now() + SignedDuration::from_hours(48));
        let _locked = verify(&mut registry, PIN, now());
        let later = now() + SignedDuration::from_secs(31);

        // Act
        let check = verify(&mut registry, PIN, later);

        // Assert
        assert_eq!(check, unlocked());
    }

    #[test]
    fn should_unlock_when_profile_has_no_pin() {
        // Arrange
        let mut registry = registry_with("melvyn");

        // Act
        let check = verify(&mut registry, "0000", now());

        // Assert
        assert_eq!(check, unlocked());
    }

    #[test]
    fn should_fail_when_stored_hash_unreadable() {
        // Arrange
        let mut registry = registry_with_pin();
        registry
            .connection
            .execute("UPDATE profiles SET pin_hash = '$argon2id$abime'", [])
            .expect("hash abîmé");

        // Act
        let result = registry.verify_pin(&melvyn(), PIN, now());

        // Assert
        assert!(matches!(result, Err(StorageError::CorruptValue)));
    }

    #[test]
    fn should_return_not_found_when_verifying_missing_profile() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let maman: ProfileId = "maman".parse().expect("identifiant valide");

        // Act
        let result = registry.verify_pin(&maman, PIN, now());

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
