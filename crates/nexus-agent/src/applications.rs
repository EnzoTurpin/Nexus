//! Applications que l'agent peut ouvrir (ADR-0017). L'agent ne connaît pas Windows : la session
//! lui donne un [`AppLauncher`], qui ne propose que les applications permises par le filtre.

use tokio_util::sync::CancellationToken;

/// Application que NEXUS peut ouvrir. Ce qui est installé est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenableApp {
    /// Identifiant de l'application pour le système.
    pub id: String,
    pub name: String,
    /// Ce qu'elle ouvre, en court, montré avec son nom : programme, « Store », « jeu Steam »…
    pub opens: String,
}

/// Échec du lanceur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LaunchError {
    /// L'application n'est plus proposée, ou a changé.
    #[error("application introuvable")]
    NotFound,
    /// L'utilisateur a refusé l'autorisation demandée par le système.
    #[error("ouverture refusée par l'utilisateur")]
    Declined,
    /// L'arrêt d'urgence est arrivé avant le lancement : rien n'a été ouvert.
    #[error("ouverture annulée")]
    Cancelled,
    #[error("applications indisponibles")]
    Unavailable,
}

/// Liste et ouvre les applications du PC. Les deux appels bloquent.
pub trait AppLauncher: Send + Sync {
    /// Applications proposées, sans tenir compte de celles que le profil bloque.
    ///
    /// # Errors
    ///
    /// [`LaunchError::Unavailable`] si le système refuse la liste.
    fn openable(&self) -> Result<Vec<OpenableApp>, LaunchError>;

    /// Ouvre `app` sans fichier, adresse ni argument, après avoir revérifié qu'elle est proposée.
    /// `cancel` est relu juste avant le lancement : un arrêt d'urgence l'empêche.
    ///
    /// # Errors
    ///
    /// [`LaunchError`] si l'application n'a pas été lancée.
    fn open(&self, app: &OpenableApp, cancel: &CancellationToken) -> Result<(), LaunchError>;
}

/// Lanceur sans application, quand seules les déclarations des outils comptent.
pub struct NoApplications;

impl AppLauncher for NoApplications {
    fn openable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        Ok(Vec::new())
    }

    fn open(&self, _app: &OpenableApp, _cancel: &CancellationToken) -> Result<(), LaunchError> {
        Err(LaunchError::NotFound)
    }
}
