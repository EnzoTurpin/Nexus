//! Sauvegarde quotidienne (ADR-0024) et effacement des copies d'avant migration (ADR-0006), pour
//! toute la vie de l'application.

use nexus_session::AppCore;
use tauri::{AppHandle, Manager as _, Runtime};

/// Lance les deux en tâche de fond.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(core) = app.try_state::<AppCore>() else {
            tracing::error!("bases non sauvegardées : cœur absent");
            return;
        };
        tokio::join!(core.run_copy_sweeps(), core.run_backups());
    });
}
