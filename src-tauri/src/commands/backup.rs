//! Commandes des sauvegardes, réglées dans les paramètres généraux (ADR-0024). Aucune ne reçoit
//! de chemin.

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::{BackupStatusDto, IpcError};
use tauri::State;

use crate::folders::SharedFolders;

#[tauri::command]
pub async fn backup_status(core: State<'_, AppCore>) -> Result<BackupStatusDto, IpcError> {
    Ok(core.backup_status().await?)
}

/// Ouvre la fenêtre de choix de Windows ; rend rien si elle est fermée.
#[tauri::command]
pub async fn choose_backup_folder(
    core: State<'_, AppCore>,
    folders: State<'_, SharedFolders>,
) -> Result<Option<BackupStatusDto>, IpcError> {
    Ok(core.choose_backup_folder(Arc::clone(&folders)).await?)
}

#[tauri::command]
pub async fn forget_backup_folder(core: State<'_, AppCore>) -> Result<BackupStatusDto, IpcError> {
    Ok(core.forget_backup_folder().await?)
}
