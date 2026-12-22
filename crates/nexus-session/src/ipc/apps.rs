//! Applications que NEXUS peut ouvrir ou que le profil bloque, montrées dans les réglages du profil (ADR-0017).

use nexus_storage::BlockedApp;
use serde::Serialize;

use crate::apps::{AppSource, InstalledApp};

/// Application de la liste. Ce qui est installé est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationDto {
    pub id: String,
    pub name: String,
    pub blocked: bool,
    /// Faux si l'application bloquée n'est plus installée ou n'est plus proposée.
    pub available: bool,
    /// Fichier du programme ouvert, pour distinguer deux applications du même nom ; absent pour
    /// une application du Store ou un dossier de Windows.
    pub program: Option<String>,
    /// Le raccourci passe ses propres arguments au programme.
    pub has_arguments: bool,
}

impl ApplicationDto {
    /// Application proposée par le système.
    pub(crate) fn offered(app: &InstalledApp, blocked: bool) -> Self {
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
            blocked,
            available: true,
            program: app.program(),
            has_arguments,
        }
    }

    /// Application bloquée que le système ne propose plus.
    pub(crate) fn unavailable(app: &BlockedApp) -> Self {
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            blocked: true,
            available: false,
            program: None,
            has_arguments: false,
        }
    }
}
