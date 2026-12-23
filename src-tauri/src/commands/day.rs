//! Commande des repères du jour (ADR-0021, D8).

use nexus_session::AppCore;
use nexus_session::ipc::{DaySummaryDto, IpcError};
use tauri::State;

#[tauri::command]
pub async fn day_summary(core: State<'_, AppCore>) -> Result<DaySummaryDto, IpcError> {
    Ok(core.day_summary().await?)
}
