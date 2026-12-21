//! Démarrage avec Windows (ADR-0016) : activé d'office une seule fois, puis réglé dans les
//! paramètres généraux. Windows fait foi : NEXUS ne garde pas sa propre copie du réglage.

use std::sync::Arc;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::ipc::AutostartStatus;

/// Windows a refusé de lire ou de changer le démarrage automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("démarrage automatique indisponible")]
pub struct AutostartError;

/// Inscription de NEXUS parmi les programmes lancés à l'ouverture de la session Windows.
pub trait Autostart: Send + Sync {
    /// Faux quand NEXUS n'est pas installé (développement) : rien ne doit être inscrit.
    fn is_available(&self) -> bool;

    /// Dit si Windows lancera NEXUS, en tenant compte du Gestionnaire des tâches.
    ///
    /// # Errors
    ///
    /// [`AutostartError`] si Windows refuse la lecture.
    fn is_enabled(&self) -> Result<bool, AutostartError>;

    /// Inscrit ou retire NEXUS.
    ///
    /// # Errors
    ///
    /// [`AutostartError`] si Windows refuse le changement.
    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError>;
}

impl AppCore {
    /// Active le démarrage avec Windows au premier lancement de l'application installée. Le
    /// passage est noté avant d'agir : au pire, NEXUS n'est pas inscrit et l'interrupteur le
    /// montre, mais il ne se réactive jamais contre un choix de l'utilisateur.
    ///
    /// # Errors
    ///
    /// [`SessionError`] si le registre ou Windows échoue.
    pub async fn apply_default_autostart(
        &self,
        autostart: Arc<dyn Autostart>,
    ) -> Result<(), SessionError> {
        if !autostart.is_available() {
            return Ok(());
        }
        let _turn = self.autostart_lock.lock().await;
        let first = self
            .with_registry(|registry| Ok(registry.claim_autostart_default()?))
            .await?;
        if first {
            blocking(move || Ok(autostart.set_enabled(true)?)).await?;
            tracing::info!("démarrage avec Windows activé d'office");
        }
        Ok(())
    }

    /// État réel du démarrage avec Windows.
    ///
    /// # Errors
    ///
    /// [`SessionError::Autostart`] si Windows refuse la lecture.
    pub async fn autostart_status(
        &self,
        autostart: Arc<dyn Autostart>,
    ) -> Result<AutostartStatus, SessionError> {
        let _turn = self.autostart_lock.lock().await;
        blocking(move || read_status(autostart.as_ref())).await
    }

    /// Change le démarrage avec Windows et rend l'état relu. Comme la clé d'API, ce réglage est
    /// commun aux profils et ne demande pas de PIN.
    ///
    /// # Errors
    ///
    /// [`SessionError::Autostart`] si NEXUS n'est pas installé ou si Windows refuse.
    pub async fn set_autostart(
        &self,
        autostart: Arc<dyn Autostart>,
        enabled: bool,
    ) -> Result<AutostartStatus, SessionError> {
        if !autostart.is_available() {
            return Err(AutostartError.into());
        }
        let _turn = self.autostart_lock.lock().await;
        // Un choix explicite vaut premier passage : il ne sera pas remplacé au lancement suivant.
        self.with_registry(|registry| Ok(registry.claim_autostart_default()?))
            .await?;
        let status = blocking(move || {
            autostart.set_enabled(enabled)?;
            read_status(autostart.as_ref())
        })
        .await?;
        tracing::info!(enabled = status.enabled, "démarrage avec Windows changé");
        Ok(status)
    }
}

fn read_status(autostart: &dyn Autostart) -> Result<AutostartStatus, SessionError> {
    let available = autostart.is_available();
    Ok(AutostartStatus {
        available,
        enabled: available && autostart.is_enabled()?,
    })
}
