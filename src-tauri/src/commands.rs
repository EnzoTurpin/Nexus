//! Commandes appelables depuis l'interface (src/constants/IPC_COMMANDS.ts).

use tauri::{AppHandle, Runtime};

/// Version de NEXUS, telle que déclarée dans Cargo.toml.
#[tauri::command]
pub fn app_version<R: Runtime>(app: AppHandle<R>) -> String {
    app.package_info().version.to_string()
}
