//! Commande des adresses trouvées sur le web (ADR-0019).

use std::sync::Arc;

use nexus_session::AppCore;
use nexus_session::ipc::IpcError;
use tauri::State;

use crate::links::WindowsBrowser;

/// Ouvre `url` dans le navigateur, si une recherche de la conversation l'a trouvée.
#[tauri::command]
pub async fn open_link(core: State<'_, AppCore>, url: String) -> Result<(), IpcError> {
    Ok(core.open_link(Arc::new(WindowsBrowser), url).await?)
}
