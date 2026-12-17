//! Application de bureau NEXUS : fenêtre principale, icône de notification et journaux.

mod commands;
mod labels;
mod logging;
mod tray;
mod window;

use tauri::{Manager as _, RunEvent};

/// Démarre NEXUS et rend la main quand l'application se termine.
///
/// # Errors
///
/// Renvoie une erreur si Tauri ne peut pas construire l'application, par exemple quand les
/// journaux ou l'icône de notification ne peuvent pas être créés.
pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        // Premier plugin enregistré : un second lancement est intercepté avant toute initialisation.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::reveal_main(app);
        }))
        .setup(|app| {
            let guard = logging::init(app.handle())?;
            app.manage(guard);
            tray::install(app.handle())?;
            tracing::info!(version = %app.package_info().version, "NEXUS a démarré");
            Ok(())
        })
        .on_window_event(window::hide_on_close)
        .invoke_handler(tauri::generate_handler![commands::app_version])
        .build(tauri::generate_context!())?;

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            logging::flush(handle);
        }
    });
    Ok(())
}
