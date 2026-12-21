//! Commandes de la clé d'API : aucune ne la renvoie (ADR-0008).

use nexus_session::AppCore;
use nexus_session::ipc::{ApiKeyStatus, IpcError};
use secrecy::SecretString;
use tauri::State;

#[tauri::command]
pub async fn api_key_status(core: State<'_, AppCore>) -> Result<ApiKeyStatus, IpcError> {
    Ok(core.api_key_status().await?)
}

#[tauri::command]
pub async fn set_api_key(core: State<'_, AppCore>, key: SecretString) -> Result<(), IpcError> {
    Ok(core.set_api_key(key).await?)
}

#[tauri::command]
pub async fn delete_api_key(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.delete_api_key().await?)
}
