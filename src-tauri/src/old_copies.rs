//! Effacement des anciennes copies des bases, pour toute la vie de l'application (ADR-0006).

use nexus_session::AppCore;
use tauri::{AppHandle, Manager as _, Runtime};

/// Lance l'effacement en tâche de fond.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(core) = app.try_state::<AppCore>() else {
            tracing::error!("copies des bases non surveillées : cœur absent");
            return;
        };
        core.run_copy_sweeps().await;
    });
}
