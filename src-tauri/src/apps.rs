//! Liste des applications de Windows (ADR-0017), lue seulement depuis Rust.

use std::sync::Arc;

use nexus_session::{
    AppCatalog, AppCatalogError, AppSource, CancellationToken, InstalledApp, LaunchError,
};
use nexus_windows::{AppsError, ShellApp, ShellSource};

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
        Ok(apps.into_iter().map(installed).collect())
    }

    fn open(&self, app: &InstalledApp, cancel: &CancellationToken) -> Result<(), LaunchError> {
        let cancel = cancel.clone();
        nexus_windows::open_app(&shell_app(app), move || cancel.is_cancelled()).map_err(|error| {
            tracing::warn!(%error, "application non ouverte");
            match error {
                AppsError::NotFound => LaunchError::NotFound,
                AppsError::Declined => LaunchError::Declined,
                AppsError::Cancelled => LaunchError::Cancelled,
                AppsError::Windows(_) | AppsError::Interrupted => LaunchError::Unavailable,
            }
        })
    }
}

fn installed(app: ShellApp) -> InstalledApp {
    InstalledApp {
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
    }
}

fn shell_app(app: &InstalledApp) -> ShellApp {
    ShellApp {
        id: app.id.clone(),
        name: app.name.clone(),
        source: match app.source.clone() {
            AppSource::Shortcut {
                target,
                has_arguments,
            } => ShellSource::Shortcut {
                target,
                has_arguments,
            },
            AppSource::Package { family } => ShellSource::Package { family },
        },
    }
}
