//! Applications à autoriser, montrées dans les réglages du profil (ADR-0017).

use nexus_storage::AllowedApp;
use serde::Serialize;

use crate::apps::{AppSource, InstalledApp};

/// Application de la liste. Ce qui est installé est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationDto {
    pub id: String,
    pub name: String,
    pub allowed: bool,
    /// Faux si l'application autorisée n'est plus installée ou n'est plus proposée.
    pub available: bool,
    /// Fichier du programme ouvert, pour distinguer deux applications du même nom ; absent pour
    /// une application du Store.
    pub program: Option<String>,
    /// Le raccourci passe ses propres arguments au programme.
    pub has_arguments: bool,
}

impl ApplicationDto {
    /// Application proposée par le système.
    pub(crate) fn offered(app: &InstalledApp, allowed: bool) -> Self {
        let (program, has_arguments) = match &app.source {
            AppSource::Shortcut {
                target,
                has_arguments,
            } => (target.rsplit('\\').next(), *has_arguments),
            AppSource::Package { .. } => (None, false),
        };
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            allowed,
            available: true,
            program: program.map(str::to_owned),
            has_arguments,
        }
    }

    /// Application autorisée que le système ne propose plus.
    pub(crate) fn unavailable(app: &AllowedApp) -> Self {
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            allowed: true,
            available: false,
            program: None,
            has_arguments: false,
        }
    }
}
