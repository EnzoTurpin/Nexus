//! Commandes des applications bloquées (ADR-0017) et de celles où NEXUS peut agir au clavier et à la souris
//! (ADR-0023), réglées par chaque profil.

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
pub async fn set_blocked_applications(
    core: State<'_, AppCore>,
    catalog: State<'_, SharedCatalog>,
    pin: Option<SecretString>,
    ids: Vec<String>,
) -> Result<Vec<ApplicationDto>, IpcError> {
    Ok(core
        .set_blocked_applications(Arc::clone(&catalog), pin, ids)
        .await?)
}

#[tauri::command]
pub async fn controllable_applications(
    core: State<'_, AppCore>,
    catalog: State<'_, SharedCatalog>,
) -> Result<Vec<ApplicationDto>, IpcError> {
    Ok(core.controllable_applications(Arc::clone(&catalog)).await?)
}

/// Remplace la liste par `ids`, PIN redemandé.
#[tauri::command]
pub async fn set_controlled_applications(
    core: State<'_, AppCore>,
    catalog: State<'_, SharedCatalog>,
    pin: Option<SecretString>,
    ids: Vec<String>,
) -> Result<Vec<ApplicationDto>, IpcError> {
    Ok(core
        .set_controlled_applications(Arc::clone(&catalog), pin, ids)
        .await?)
}

/// Sites où NEXUS n'agit jamais pour ce profil, en plus des banques qu'il connaît.
#[tauri::command]
pub async fn refused_sites(core: State<'_, AppCore>) -> Result<Vec<String>, IpcError> {
    Ok(core.refused_sites().await?)
}

/// Remplace la liste par `sites`, PIN redemandé.
#[tauri::command]
pub async fn set_refused_sites(
    core: State<'_, AppCore>,
    pin: Option<SecretString>,
    sites: Vec<String>,
) -> Result<Vec<String>, IpcError> {
    Ok(core.set_refused_sites(pin, sites).await?)
}
