//! Hachage du PIN avec Argon2id (ADR-0007).
//!
//! Paramètres par défaut de la crate `argon2`, conformes aux recommandations OWASP ; le sel est
//! tiré du générateur aléatoire du système. Le PIN en clair n'est ni gardé ni journalisé.

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash};

use crate::error::StorageError;

/// Hache un PIN ; renvoie la chaîne PHC à stocker (`$argon2id$...`).
pub(crate) fn hash_pin(pin: &str) -> Result<String, StorageError> {
    let hash = Argon2::default()
        .hash_password(pin.as_bytes())
        .map_err(StorageError::PinHash)?;
    Ok(hash.to_string())
}

/// Vérifie un PIN contre la chaîne PHC stockée.
pub(crate) fn pin_matches(pin: &str, stored: &str) -> Result<bool, StorageError> {
    let hash = PasswordHash::new(stored).map_err(|_| StorageError::CorruptValue)?;
    match Argon2::default().verify_password(pin.as_bytes(), &hash) {
        Ok(()) => Ok(true),
        Err(password_hash::Error::PasswordInvalid) => Ok(false),
        Err(error) => Err(StorageError::PinHash(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_produce_argon2id_phc_string_when_hashing() {
        // Arrange
        let pin = "4821";

        // Act
        let hash = hash_pin(pin).expect("PIN haché");

        // Assert
        assert!(hash.starts_with("$argon2id$"));
    }

    #[test]
    fn should_use_distinct_salts_when_hashing_same_pin_twice() {
        // Arrange
        let pin = "4821";

        // Act
        let first = hash_pin(pin).expect("PIN haché");
        let second = hash_pin(pin).expect("PIN haché");

        // Assert
        assert_ne!(first, second);
    }

    #[test]
    fn should_match_when_pin_is_correct() {
        // Arrange
        let stored = hash_pin("4821").expect("PIN haché");

        // Act
        let matches = pin_matches("4821", &stored).expect("vérification faite");

        // Assert
        assert!(matches);
    }

    #[test]
    fn should_not_match_when_pin_is_wrong() {
        // Arrange
        let stored = hash_pin("4821").expect("PIN haché");

        // Act
        let matches = pin_matches("4822", &stored).expect("vérification faite");

        // Assert
        assert!(!matches);
    }

    #[test]
    fn should_fail_when_stored_hash_is_corrupt() {
        // Arrange
        let stored = "$argon2id$pas-un-hash";

        // Act
        let result = pin_matches("4821", stored);

        // Assert
        assert!(matches!(result, Err(StorageError::CorruptValue)));
    }
}
