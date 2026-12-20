//! Clé d'API, commune aux profils (ADR-0008, ADR-0014).
//!
//! Tant qu'aucune clé n'est enregistrée, elle se saisit sans profil. Ensuite, la changer ou la
//! supprimer demande un profil déverrouillé et son PIN. Aucune opération ne renvoie la clé.

use std::sync::Arc;

use nexus_agent::SecretString;
use secrecy::ExposeSecret;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::ipc::ApiKeyStatus;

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

    /// Enregistre ou remplace la clé. Remplacer une clé exige le profil actif et son PIN ; le
    /// tour en cours est alors annulé, et le suivant utilise la nouvelle clé.
    ///
    /// # Errors
    ///
    /// Clé mal formée, PIN refusé, pas de profil actif alors qu'une clé existe, ou
    /// Gestionnaire d'identifiants indisponible.
    pub async fn set_api_key(
        &self,
        key: SecretString,
        pin: Option<SecretString>,
    ) -> Result<(), SessionError> {
        let key = checked_key(&key)?;
        let _change = self.key_change.lock().await;
        if self.api_key_status().await?.configured {
            self.authorize_key_change(pin).await?;
        }
        let vault = Arc::clone(&self.vault);
        blocking(move || vault.store(&key)).await?;
        self.forget_agent().await?;
        tracing::info!("clé d'API enregistrée");
        Ok(())
    }

    /// Supprime la clé, profil actif et PIN exigés ; le tour en cours est annulé.
    ///
    /// # Errors
    ///
    /// Pas de profil actif, PIN refusé, ou Gestionnaire d'identifiants indisponible.
    pub async fn delete_api_key(&self, pin: Option<SecretString>) -> Result<(), SessionError> {
        let _change = self.key_change.lock().await;
        self.authorize_key_change(pin).await?;
        let vault = Arc::clone(&self.vault);
        blocking(move || vault.delete()).await?;
        self.forget_agent().await?;
        tracing::info!("clé d'API supprimée");
        Ok(())
    }

    async fn authorize_key_change(&self, pin: Option<SecretString>) -> Result<(), SessionError> {
        let session = self.active().await?;
        self.unlock_again(&session.profile, pin).await?;
        Ok(())
    }

    /// Annule le tour en cours et détruit l'agent du profil actif : le prochain envoi le recrée
    /// avec la nouvelle clé.
    async fn forget_agent(&self) -> Result<(), SessionError> {
        let session = self.session.lock().await.clone();
        if let Some(session) = session {
            session.cancel_turn()?;
            session.drop_agent().await;
        }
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
