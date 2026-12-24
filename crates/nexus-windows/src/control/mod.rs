//! Clavier et souris dans une seule fenêtre (ADR-0023). Chaque action vérifie juste avant de partir que
//! cette fenêtre est devant, que l'utilisateur ne touche à rien, et que la cible n'a pas changé.

use windows::core::HRESULT;

use crate::com::Interrupted;
use crate::screen::ScreenError;

mod act;
mod browser;
#[cfg(test)]
mod browser_live_tests;
mod element;
mod input;
mod picture;
mod program;
mod target;
mod watch;

pub use browser::BrowserPart;
pub use element::{Element, ElementKind};
pub use input::{Button, Key, Stroke};
pub use picture::{PictureFrame, PicturePart};
pub use program::Program;
pub use target::ControlledWindow;
pub use watch::UserWatch;

/// Point de l'écran, en pixels du bureau entier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// Action refusée ou impossible. Sauf mention contraire, rien n'a été fait.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ControlError {
    #[error("Windows refuse ({0})")]
    Windows(HRESULT),
    #[error("appel à Windows interrompu")]
    Interrupted,
    #[error("aucune fenêtre à piloter")]
    NoWindow,
    #[error("NEXUS ne se pilote pas lui-même")]
    OwnWindow,
    #[error("fenêtre lancée en administrateur")]
    Elevated,
    #[error("la fenêtre de la tâche n'est plus devant")]
    NotInFront,
    #[error("ce point n'appartient pas à la fenêtre de la tâche")]
    Elsewhere,
    /// Une saisie de texte a pu commencer.
    #[error("l'utilisateur a repris la main")]
    UserActive,
    #[error("Windows est verrouillé")]
    Away,
    #[error("champ de mot de passe")]
    Password,
    /// Une saisie de texte a pu commencer.
    #[error("la cible a changé")]
    Changed,
    #[error("touche ou caractère impossible à taper")]
    Unsupported,
    /// Windows n'a accepté qu'une partie des événements ; les touches sont relâchées.
    #[error("Windows a refusé la frappe ou le clic")]
    Blocked,
}

impl From<windows::core::Error> for ControlError {
    fn from(error: windows::core::Error) -> Self {
        Self::Windows(error.code())
    }
}

impl From<Interrupted> for ControlError {
    fn from(_: Interrupted) -> Self {
        Self::Interrupted
    }
}

impl From<ScreenError> for ControlError {
    fn from(error: ScreenError) -> Self {
        match error {
            ScreenError::Refused(error) | ScreenError::OwnWindow(error) => error.into(),
            ScreenError::NewWindow => Self::Changed,
            ScreenError::Empty => Self::NoWindow,
        }
    }
}

#[cfg(test)]
mod live_tests;
