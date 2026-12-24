//! Commandes des souvenirs du profil ouvert (ADR-0027).

use nexus_session::AppCore;
use nexus_session::ipc::{IpcError, MemoryDto};
use tauri::State;

#[tauri::command]
pub async fn memories(core: State<'_, AppCore>) -> Result<Vec<MemoryDto>, IpcError> {
    Ok(core.memories().await?)
}

#[tauri::command]
pub async fn correct_memory(
    core: State<'_, AppCore>,
    id: i64,
    shown: String,
    content: String,
) -> Result<Vec<MemoryDto>, IpcError> {
    Ok(core.correct_memory(id, shown, content).await?)
}

#[tauri::command]
pub async fn forget_memory(
    core: State<'_, AppCore>,
    id: i64,
    shown: String,
) -> Result<Vec<MemoryDto>, IpcError> {
    Ok(core.forget_memory(id, shown).await?)
}
