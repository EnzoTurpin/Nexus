//! Fenêtre principale. La fermer la masque seulement : NEXUS reste dans la zone de notification,
//! et seul le menu « Quitter » l'arrête.

use nexus_session::AppCore;
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, Manager as _, Runtime, UserAttentionType, Webview, Window, WindowEvent};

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

/// Montre la fenêtre principale sans lui donner le clavier : ouverte par une phrase entendue, elle ne
/// doit pas recevoir ce que l'utilisateur tape ailleurs, et qui vaudrait réponse.
pub fn show_main_quietly<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        tracing::warn!("fenêtre principale introuvable");
        return;
    };
    let shown = window.hwnd().map(nexus_windows::show_without_focus);
    if let Ok(Err(error)) = &shown {
        tracing::warn!(code = %error.code(), "fenêtre non montrée par Windows");
    }
    let steps = [
        ("hwnd", shown.map(|_| ())),
        // Déjà visible, elle n'est pas activée ; Tauri apprend qu'elle l'est.
        ("show", window.show()),
        (
            "attention",
            window.request_user_attention(Some(UserAttentionType::Critical)),
        ),
    ];
    for (step, result) in steps {
        if let Err(error) = result {
            tracing::warn!(step, %error, "affichage de la fenêtre principale incomplet");
        }
    }
}

/// Ferme le micro quand la fenêtre se ferme ou se réduit : son témoin ne se verrait plus (ADR-0020).
/// Fermée, elle fait aussi taire NEXUS ; réduite, elle le laisse finir.
pub fn stop_voice_when_hidden<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    // Windows réduit une fenêtre en lui donnant une taille nulle.
    let hidden = match event {
        WindowEvent::CloseRequested { .. } => true,
        WindowEvent::Resized(size) => size.width == 0 && size.height == 0,
        _ => false,
    };
    if !hidden || window.label() != MAIN_WINDOW {
        return;
    }
    let closed = matches!(event, WindowEvent::CloseRequested { .. });
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let core = app.state::<AppCore>();
        if let Err(error) = core.cancel_listening().await {
            tracing::error!(%error, "micro non fermé avec la fenêtre");
        }
        if closed && let Err(error) = core.stop_speaking().await {
            tracing::error!(%error, "lecture non coupée avec la fenêtre");
        }
    });
}

/// Ferme le micro et fait taire NEXUS quand la page se recharge : la nouvelle n'en sait rien.
pub fn stop_voice_on_reload<R: Runtime>(webview: &Webview<R>, payload: &PageLoadPayload<'_>) {
    if payload.event() != PageLoadEvent::Started {
        return;
    }
    let app = webview.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let Some(core) = app.try_state::<AppCore>() else {
            return;
        };
        if let Err(error) = core.unwatch_voice().await {
            tracing::error!(%error, "voix non coupée au rechargement");
        }
    });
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
