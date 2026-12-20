//! Clé d'API rangée dans le Gestionnaire d'identifiants Windows (ADR-0008).
//!
//! Les erreurs du trousseau ne sont ni gardées ni journalisées telles quelles : certaines
//! portent les octets du secret.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error as KeyringError};
use secrecy::{ExposeSecret, SecretString};

use crate::error::SessionError;

const SERVICE: &str = "NEXUS";
const USER: &str = "anthropic-api-key";

/// Coffre de la clé d'API, commun aux profils.
pub struct KeyVault {
    store: Arc<CredentialStore>,
    /// En développement, la clé peut venir de `ANTHROPIC_API_KEY` ; jamais en test.
    development_fallback: bool,
}

impl KeyVault {
    /// Coffre du Gestionnaire d'identifiants Windows.
    ///
    /// # Errors
    ///
    /// [`SessionError::KeyringUnavailable`] si le Gestionnaire ne répond pas.
    #[cfg(windows)]
    pub fn windows() -> Result<Self, SessionError> {
        let store = windows_native_keyring_store::Store::new().map_err(unavailable)?;
        Ok(Self {
            store,
            development_fallback: true,
        })
    }

    /// Coffre posé sur `store`, un trousseau en mémoire pour les tests.
    #[must_use]
    pub fn with_store(store: Arc<CredentialStore>) -> Self {
        Self {
            store,
            development_fallback: false,
        }
    }

    /// Indique si une clé est enregistrée.
    ///
    /// # Errors
    ///
    /// [`SessionError::KeyringUnavailable`] si le Gestionnaire échoue.
    pub fn exists(&self) -> Result<bool, SessionError> {
        Ok(self.stored()?.is_some())
    }

    /// Lit la clé, réservée à la construction de l'agent : aucune commande ne la renvoie.
    pub(crate) fn read(&self) -> Result<Option<SecretString>, SessionError> {
        let stored = self.stored()?;
        if stored.is_none() && self.development_fallback {
            return Ok(development_key());
        }
        Ok(stored)
    }

    fn stored(&self) -> Result<Option<SecretString>, SessionError> {
        match self.entry()?.get_password() {
            Ok(key) => Ok(Some(SecretString::from(key))),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }

    /// Enregistre ou remplace la clé.
    pub(crate) fn store(&self, key: &SecretString) -> Result<(), SessionError> {
        self.entry()?
            .set_password(key.expose_secret())
            .map_err(unavailable)
    }

    /// Supprime la clé ; sans clé enregistrée, rien ne change.
    pub(crate) fn delete(&self) -> Result<(), SessionError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn entry(&self) -> Result<Entry, SessionError> {
        Entry::new_in_store(&self.store, SERVICE, USER).map_err(unavailable)
    }
}

/// Remplace une erreur du trousseau par une erreur sans contenu, et ne garde que sa nature.
fn unavailable(error: KeyringError) -> SessionError {
    let kind = match error {
        KeyringError::PlatformFailure(_) => "plateforme",
        KeyringError::NoStorageAccess(_) => "accès refusé",
        KeyringError::BadEncoding(_) | KeyringError::BadDataFormat(..) => "valeur illisible",
        _ => "autre",
    };
    tracing::warn!(kind, "échec du Gestionnaire d'identifiants");
    SessionError::KeyringUnavailable
}

/// En développement seulement, la clé peut venir de `ANTHROPIC_API_KEY` (ADR-0008) : ce code
/// n'existe pas dans la version installée.
#[cfg(debug_assertions)]
fn development_key() -> Option<SecretString> {
    match std::env::var("ANTHROPIC_API_KEY") {
        Ok(key) => Some(SecretString::from(key)),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => {
            tracing::warn!("ANTHROPIC_API_KEY illisible : ignorée");
            None
        }
    }
}

#[cfg(not(debug_assertions))]
const fn development_key() -> Option<SecretString> {
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    pub(crate) fn memory_vault() -> KeyVault {
        let store = keyring_core::mock::Store::new().expect("trousseau en mémoire");
        KeyVault::with_store(store)
    }

    #[test]
    fn should_read_stored_key_when_key_saved() {
        // Arrange
        let vault = memory_vault();
        vault
            .store(&SecretString::from("sk-ant-TEMOIN"))
            .expect("clé enregistrée");

        // Act
        let read = vault.stored().expect("clé lue");

        // Assert
        assert_eq!(read.expect("clé présente").expose_secret(), "sk-ant-TEMOIN");
    }

    #[test]
    fn should_forget_key_when_deleted() {
        // Arrange
        let vault = memory_vault();
        vault
            .store(&SecretString::from("sk-ant-TEMOIN"))
            .expect("clé enregistrée");

        // Act
        vault.delete().expect("clé supprimée");

        // Assert
        assert!(vault.entry().expect("entrée").get_password().is_err());
    }

    #[test]
    fn should_accept_deletion_when_no_key_saved() {
        // Arrange
        let vault = memory_vault();

        // Act
        let deleted = vault.delete();

        // Assert
        assert!(deleted.is_ok());
    }
}
