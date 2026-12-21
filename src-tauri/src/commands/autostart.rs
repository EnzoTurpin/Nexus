//! Commandes du démarrage avec Windows, réglé dans les paramètres généraux (ADR-0016).

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::{AutostartStatus, IpcError};
use tauri::State;

use crate::autostart::SharedAutostart;

#[tauri::command]
pub async fn autostart_status(
    core: State<'_, AppCore>,
    autostart: State<'_, SharedAutostart>,
) -> Result<AutostartStatus, IpcError> {
    Ok(core.autostart_status(Arc::clone(&autostart)).await?)
}

#[tauri::command]
pub async fn set_autostart(
    core: State<'_, AppCore>,
    autostart: State<'_, SharedAutostart>,
    enabled: bool,
) -> Result<AutostartStatus, IpcError> {
    Ok(core.set_autostart(Arc::clone(&autostart), enabled).await?)
}
