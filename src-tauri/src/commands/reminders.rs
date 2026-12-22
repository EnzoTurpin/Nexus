//! Commandes des rappels manqués (ADR-0016, D7).

use nexus_session::AppCore;
use nexus_session::ipc::{IpcError, MissedRemindersDto};
use tauri::State;

#[tauri::command]
pub async fn missed_reminders(core: State<'_, AppCore>) -> Result<MissedRemindersDto, IpcError> {
    Ok(core.missed_reminders().await?)
}

/// Note vus les rappels `ids` de `profile`, s'il est ouvert, et rend ceux qui restent.
#[tauri::command]
pub async fn acknowledge_missed_reminders(
    core: State<'_, AppCore>,
    profile: String,
    ids: Vec<i64>,
) -> Result<MissedRemindersDto, IpcError> {
    Ok(core.acknowledge_missed_reminders(&profile, ids).await?)
}
