//! Commandes des dossiers autorisés, réglés par chaque profil (ADR-0018). Aucune ne reçoit de
//! chemin.

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::{AllowedFolderDto, IpcError};
use secrecy::SecretString;
use tauri::State;

use crate::folders::SharedFolders;

#[tauri::command]
pub async fn allowed_folders(
    core: State<'_, AppCore>,
    folders: State<'_, SharedFolders>,
) -> Result<Vec<AllowedFolderDto>, IpcError> {
    Ok(core.allowed_folders(Arc::clone(&folders)).await?)
}

/// Ouvre la fenêtre de choix de Windows, une fois le PIN vérifié ; rend rien si elle est fermée.
#[tauri::command]
pub async fn add_folder(
    core: State<'_, AppCore>,
    folders: State<'_, SharedFolders>,
    pin: Option<SecretString>,
) -> Result<Option<Vec<AllowedFolderDto>>, IpcError> {
    Ok(core.add_folder(Arc::clone(&folders), pin).await?)
}

#[tauri::command]
pub async fn remove_folder(
    core: State<'_, AppCore>,
    folders: State<'_, SharedFolders>,
    pin: Option<SecretString>,
    id: i64,
) -> Result<Vec<AllowedFolderDto>, IpcError> {
    Ok(core.remove_folder(Arc::clone(&folders), pin, id).await?)
}
