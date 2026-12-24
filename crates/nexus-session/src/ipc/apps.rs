//! Applications d'une liste à cocher dans les réglages du profil : bloquées (ADR-0017) ou pilotables
//! (ADR-0023).

use nexus_storage::ChosenApp;
use serde::Serialize;

use crate::apps::{AppSource, InstalledApp};

/// Application de la liste. Ce qui est installé est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationDto {
    pub id: String,
    pub name: String,
    /// Cochée dans cette liste.
    pub selected: bool,
    /// Faux si l'application cochée n'est plus installée ou n'est plus proposée.
    pub available: bool,
    /// Fichier du programme ouvert, pour distinguer deux applications du même nom ; absent pour
    /// une application du Store ou un dossier de Windows.
    pub program: Option<String>,
    /// Le raccourci passe ses propres arguments au programme.
    pub has_arguments: bool,
}

impl ApplicationDto {
    /// Application proposée par le système.
    pub(crate) fn offered(app: &InstalledApp, selected: bool) -> Self {
        let has_arguments = matches!(
            &app.source,
            AppSource::Shortcut {
                has_arguments: true,
                ..
            }
        );
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            selected,
            available: true,
            program: app.program(),
            has_arguments,
        }
    }

    /// Application cochée que le système ne propose plus.
    pub(crate) fn unavailable(app: &ChosenApp) -> Self {
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            selected: true,
            available: false,
            program: None,
            has_arguments: false,
        }
    }
}
