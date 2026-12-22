//! Commandes des applications autorisées, réglées par chaque profil (ADR-0017).

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::{ApplicationDto, IpcError};
use secrecy::SecretString;
use tauri::State;

use crate::apps::SharedCatalog;

#[tauri::command]
pub async fn applications(
    core: State<'_, AppCore>,
    catalog: State<'_, SharedCatalog>,
) -> Result<Vec<ApplicationDto>, IpcError> {
    Ok(core.applications(Arc::clone(&catalog)).await?)
}

/// Remplace la liste par `ids`, PIN redemandé.
#[tauri::command]
pub async fn set_allowed_applications(
    core: State<'_, AppCore>,
    catalog: State<'_, SharedCatalog>,
    pin: Option<SecretString>,
    ids: Vec<String>,
) -> Result<Vec<ApplicationDto>, IpcError> {
    Ok(core
        .set_allowed_applications(Arc::clone(&catalog), pin, ids)
        .await?)
}
