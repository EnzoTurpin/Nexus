//! Commandes des sauvegardes, réglées dans les paramètres généraux (ADR-0024). Aucune ne reçoit
//! de chemin.

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::{BackupCopyDto, BackupStatusDto, IpcError};
use secrecy::SecretString;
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

#[tauri::command]
pub async fn profile_backups(
    core: State<'_, AppCore>,
    id: String,
) -> Result<Vec<BackupCopyDto>, IpcError> {
    Ok(core.profile_backups(&id).await?)
}

#[tauri::command]
pub async fn restore_profile(
    core: State<'_, AppCore>,
    id: String,
    copy: BackupCopyDto,
    pin: Option<SecretString>,
) -> Result<(), IpcError> {
    Ok(core.restore_profile(&id, copy, pin).await?)
}
