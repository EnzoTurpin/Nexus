//! Liste des applications de Windows (ADR-0017), lue seulement depuis Rust.

use std::sync::Arc;

use nexus_session::{AppCatalog, AppCatalogError, AppSource, InstalledApp};
use nexus_windows::ShellSource;

/// Liste partagée avec les commandes.
pub type SharedCatalog = Arc<dyn AppCatalog>;

/// Applications du menu Démarrer de l'utilisateur courant.
pub struct WindowsApps;

impl AppCatalog for WindowsApps {
    fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
        let apps = nexus_windows::installed_apps().map_err(|error| {
            tracing::warn!(%error, "liste des applications non lue");
            AppCatalogError
        })?;
        Ok(apps
            .into_iter()
            .map(|app| InstalledApp {
                id: app.id,
                name: app.name,
                source: match app.source {
                    ShellSource::Shortcut {
                        target,
                        has_arguments,
                    } => AppSource::Shortcut {
                        target,
                        has_arguments,
                    },
                    ShellSource::Package { family } => AppSource::Package { family },
                },
            })
            .collect())
    }
}
