//! Fenêtre principale. La fermer la masque seulement : NEXUS reste dans la zone de notification,
//! et seul le menu « Quitter » l'arrête.

use tauri::{AppHandle, Manager as _, Runtime, Window, WindowEvent};

/// Étiquette de la fenêtre principale dans tauri.conf.json.
pub const MAIN_WINDOW: &str = "main";

/// Affiche la fenêtre principale au premier plan, même masquée ou réduite.
pub fn reveal_main<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        tracing::warn!("fenêtre principale introuvable");
        return;
    };
    let steps = [
        ("show", window.show()),
        ("unminimize", window.unminimize()),
        ("set_focus", window.set_focus()),
    ];
    for (step, result) in steps {
        if let Err(error) = result {
            tracing::warn!(step, %error, "affichage de la fenêtre principale incomplet");
        }
    }
}

/// Masque la fenêtre principale au lieu de la fermer.
pub fn hide_on_close<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.label() == MAIN_WINDOW
    {
        api.prevent_close();
        if let Err(error) = window.hide() {
            tracing::warn!(%error, "impossible de masquer la fenêtre principale");
        }
    }
}
