//! Ce que l'agent demande au PC pour agir dans une fenêtre (ADR-0023). Il ne connaît ni la souris ni le
//! clavier : la session lui donne un [`WindowPilot`], qui revérifie tout juste avant chaque action.

use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::{KeyPress, Target};
use crate::applications::{LaunchError, OpenableApp};
use crate::screen::Screenshot;

/// Point d'une image de la fenêtre, compté depuis son coin en haut à gauche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicturePoint {
    pub x: u32,
    pub y: u32,
}

/// Rectangle d'une image de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureArea {
    pub from: PicturePoint,
    pub to: PicturePoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

/// Action dans la fenêtre. Le texte à écrire est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub enum WindowAct {
    Click {
        at: PicturePoint,
        button: MouseButton,
        times: usize,
    },
    /// Crans de molette, vers la droite et vers le bas.
    Scroll {
        at: PicturePoint,
        right: i32,
        down: i32,
    },
    Press(KeyPress),
    Write(String),
}

/// Raison d'appeler l'utilisateur pendant une tâche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallReason {
    /// Une action demande un accord de plus.
    Sensitive,
    /// La tâche a atteint sa limite.
    Limit,
}

/// Action refusée ou impossible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PilotError {
    #[error("aucune fenêtre ouverte")]
    NoWindow,
    #[error("application lancée en administrateur")]
    Elevated,
    /// Une saisie de texte a pu commencer.
    #[error("l'utilisateur a repris la main")]
    UserActive,
    #[error("Windows est verrouillé")]
    Away,
    /// Une autre fenêtre est passée devant, ou recouvre le point visé.
    #[error("la fenêtre de la tâche n'est plus devant")]
    Covered,
    #[error("champ de mot de passe")]
    Password,
    /// Une saisie de texte a pu commencer.
    #[error("la cible a changé")]
    Changed,
    #[error("point hors de l'image, ou touche impossible à taper")]
    Unsupported,
    #[error("Windows ou l'application n'a pas répondu")]
    Unavailable,
}

/// Fenêtres des applications que le PC permet de piloter.
pub trait WindowPilot: Send + Sync {
    /// Applications installées où NEXUS pourrait agir. L'appel bloque.
    ///
    /// # Errors
    ///
    /// [`LaunchError::Unavailable`] si le système refuse la liste.
    fn controllable(&self) -> Result<Vec<OpenableApp>, LaunchError>;

    /// Fenêtre ouverte de `app`, sans y toucher. L'appel bloque.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si l'application n'a pas de fenêtre que NEXUS puisse piloter.
    fn find(&self, app: &OpenableApp) -> Result<Arc<dyn PilotedWindow>, PilotError>;

    /// Appelle l'utilisateur : une notification, et la fenêtre de NEXUS. Un échec est journalisé.
    fn call_user(&self, reason: CallReason);

    /// Retire l'appel, une fois la réponse donnée.
    fn end_call(&self);
}

/// Fenêtre d'une tâche. Tous ces appels bloquent.
pub trait PilotedWindow: Send + Sync {
    /// Met la fenêtre devant et attend que l'utilisateur ait lâché la souris et le clavier. À partir de là, le
    /// moindre geste de sa part fait échouer les autres appels.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si la fenêtre a disparu ou si l'utilisateur se sert du PC.
    fn take_over(&self, cancel: &CancellationToken) -> Result<(), PilotError>;

    /// Vérifie que la fenêtre est toujours devant et que l'utilisateur n'a touché à rien.
    ///
    /// # Errors
    ///
    /// [`PilotError`], ce qui a changé.
    fn check(&self) -> Result<(), PilotError>;

    /// Adresses des pages affichées, si la fenêtre est celle d'un navigateur ; vides tant qu'il ne les donne
    /// pas.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si le navigateur ne répond pas.
    fn pages(&self) -> Result<Option<Vec<String>>, PilotError>;

    /// Image de la fenêtre, et d'elle seule, à la taille que donne `fit`. Les points des actions qui suivent
    /// s'y rapportent.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si aucune image n'a été prise.
    fn picture(&self, fit: fn(u32, u32) -> (u32, u32)) -> Result<Screenshot, PilotError>;

    /// Image agrandie d'une partie de la dernière image.
    ///
    /// # Errors
    ///
    /// Celles de [`Self::picture`] ; [`PilotError::Unsupported`] si `area` en sort.
    fn enlarged(
        &self,
        area: PictureArea,
        fit: fn(u32, u32) -> (u32, u32),
    ) -> Result<Screenshot, PilotError>;

    /// Élément que `act` toucherait, à montrer aux règles.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si l'élément ne se lit pas.
    fn target(&self, act: &WindowAct) -> Result<Target, PilotError>;

    /// Élément qui a le clavier.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si l'élément ne se lit pas.
    fn focused(&self) -> Result<Target, PilotError>;

    /// Fait `act`, seulement si [`Self::target`] vient d'en lire l'élément et qu'il n'a pas changé.
    ///
    /// # Errors
    ///
    /// [`PilotError`] ; rien n'a été fait, sauf le début d'un texte.
    fn perform(&self, act: &WindowAct) -> Result<(), PilotError>;
}

/// Aucune fenêtre, quand seules les déclarations des outils comptent.
pub struct NoWindows;

impl WindowPilot for NoWindows {
    fn controllable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        Ok(Vec::new())
    }

    fn find(&self, _app: &OpenableApp) -> Result<Arc<dyn PilotedWindow>, PilotError> {
        Err(PilotError::NoWindow)
    }

    fn call_user(&self, _reason: CallReason) {}

    fn end_call(&self) {}
}
