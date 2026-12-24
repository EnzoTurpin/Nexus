//! Clé d'API, commune aux profils (ADR-0008, ADR-0014).
//!
//! Elle se règle dans les paramètres généraux, à l'écran des profils, sans profil ni PIN : dans
//! un foyer, quiconque est devant le PC peut la poser, la changer ou la supprimer. Ce risque est
//! accepté (amendement de l'ADR-0014, étape 5) ; tout programme de la session Windows peut de
//! toute façon réécrire l'entrée du Gestionnaire d'identifiants. Aucune opération ne renvoie
//! la clé.

use std::sync::Arc;
use std::time::Duration;

use nexus_agent::SecretString;
use secrecy::ExposeSecret;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::ipc::ApiKeyStatus;

/// Attente du Gestionnaire d'identifiants. Au-delà, l'écran des profils se débloque et l'échec est dit.
const KEYRING_REPLY: Duration = Duration::from_secs(10);

const KEY_PREFIX: &str = "sk-ant-";
const KEY_MIN_CHARS: usize = 20;
const KEY_MAX_CHARS: usize = 256;

impl AppCore {
    /// Indique si une clé est enregistrée.
    ///
    /// # Errors
    ///
    /// [`SessionError::KeyringUnavailable`] si le Gestionnaire d'identifiants échoue.
    pub async fn api_key_status(&self) -> Result<ApiKeyStatus, SessionError> {
        let vault = Arc::clone(&self.vault);
        let configured = blocking(move || vault.exists()).await?;
        Ok(ApiKeyStatus { configured })
    }

    /// Enregistre ou remplace la clé, quand aucun profil n'est ouvert.
    ///
    /// # Errors
    ///
    /// Clé mal formée, [`SessionError::ProfileOpen`] si un profil est ouvert, ou Gestionnaire
    /// d'identifiants indisponible.
    pub async fn set_api_key(&self, key: SecretString) -> Result<(), SessionError> {
        let key = checked_key(&key)?;
        let vault = Arc::clone(&self.vault);
        self.change_key(KEYRING_REPLY, move || vault.store(&key))
            .await?;
        tracing::info!("clé d'API enregistrée");
        Ok(())
    }

    /// Supprime la clé, quand aucun profil n'est ouvert.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert, ou Gestionnaire d'identifiants
    /// indisponible.
    pub async fn delete_api_key(&self) -> Result<(), SessionError> {
        let vault = Arc::clone(&self.vault);
        self.change_key(KEYRING_REPLY, move || vault.delete())
            .await?;
        tracing::info!("clé d'API supprimée");
        Ok(())
    }

    /// Applique `change` à la clé si aucun profil n'est ouvert. Le verrou de la session reste
    /// tenu jusqu'à la fin de l'écriture : aucun profil ne s'ouvre entre la vérification et le
    /// changement, et deux changements ne se croisent pas. Pendant l'écriture, les commandes qui
    /// lisent la session attendent : c'est sans effet à l'écran des profils, où aucun ne l'est.
    /// Une clé mal formée est refusée avant ce contrôle, sans rien toucher. Après `reply`, l'attente
    /// s'arrête, mais Windows peut encore finir l'écriture : la suivante passe après elle.
    pub(crate) async fn change_key<F>(&self, reply: Duration, change: F) -> Result<(), SessionError>
    where
        F: FnOnce() -> Result<(), SessionError> + Send + 'static,
    {
        let slot = self.session.lock().await;
        if slot.is_some() {
            return Err(SessionError::ProfileOpen);
        }
        let writes = Arc::clone(&self.key_writes);
        let write = async {
            let turn = writes.lock_owned().await;
            blocking(move || {
                let changed = change();
                drop(turn);
                changed
            })
            .await
        };
        tokio::time::timeout(reply, write)
            .await
            .map_err(|_elapsed| {
                tracing::error!("le Gestionnaire d'identifiants ne répond pas");
                SessionError::KeyringUnavailable
            })??;
        drop(slot);
        Ok(())
    }
}

/// Clé débarrassée des espaces autour, si elle a la forme d'une clé Anthropic. Une clé bien
/// formée peut encore être refusée par l'API, au premier envoi.
fn checked_key(key: &SecretString) -> Result<SecretString, SessionError> {
    let trimmed = key.expose_secret().trim();
    let chars = trimmed.chars().count();
    let well_formed = trimmed.starts_with(KEY_PREFIX)
        && (KEY_MIN_CHARS..=KEY_MAX_CHARS).contains(&chars)
        && trimmed.chars().all(|c| c.is_ascii_graphic());
    if !well_formed {
        return Err(SessionError::InvalidApiKeyFormat);
    }
    Ok(SecretString::from(trimmed.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_trim_key_when_pasted_with_spaces() {
        // Arrange
        let key = SecretString::from("  sk-ant-TEMOIN-0123456789  ");

        // Act
        let checked = checked_key(&key).expect("clé bien formée");

        // Assert
        assert_eq!(checked.expose_secret(), "sk-ant-TEMOIN-0123456789");
    }

    #[test]
    fn should_reject_key_when_prefix_missing() {
        // Arrange
        let key = SecretString::from("pk-live-0123456789abcdef");

        // Act
        let checked = checked_key(&key);

        // Assert
        assert!(matches!(checked, Err(SessionError::InvalidApiKeyFormat)));
    }

    #[test]
    fn should_reject_key_when_too_short() {
        // Arrange
        let key = SecretString::from("sk-ant-court");

        // Act
        let checked = checked_key(&key);

        // Assert
        assert!(matches!(checked, Err(SessionError::InvalidApiKeyFormat)));
    }

    #[test]
    fn should_reject_key_when_it_contains_inner_space() {
        // Arrange
        let key = SecretString::from("sk-ant-TEMOIN 0123456789");

        // Act
        let checked = checked_key(&key);

        // Assert
        assert!(matches!(checked, Err(SessionError::InvalidApiKeyFormat)));
    }
}
