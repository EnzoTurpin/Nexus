//! Arrêt d'urgence (ADR-0009) : Ctrl+Alt+Échap, où que soit le focus, et l'élément du menu de
//! l'icône de notification.
//!
//! Il annule le tour en cours, ses confirmations et une compaction en cours, puis émet
//! l'événement global `emergency-stop`, sans contenu, pour que l'interface ferme ses boîtes.

use std::sync::atomic::{AtomicBool, Ordering};

use nexus_session::AppCore;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, Runtime, State};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt as _, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

/// Événement global émis après un arrêt d'urgence (`src/constants/IPC_EVENTS.ts`).
pub const EVENT: &str = "emergency-stop";

/// Le raccourci est-il enregistré ? Une autre application a pu le prendre avant NEXUS.
#[derive(Default)]
pub struct EmergencyShortcut {
    /// Le plugin de raccourcis est installé : sans lui, aucun essai n'est possible.
    plugin: AtomicBool,
    registered: AtomicBool,
    /// Un essai d'enregistrement est en cours : deux déverrouillages proches n'en lancent qu'un.
    attempting: AtomicBool,
}

/// État du raccourci, pour que l'interface prévienne s'il ne répond pas.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmergencyShortcutStatus {
    registered: bool,
    /// Raccourci au format de Tauri, par exemple `control+alt+Escape`.
    shortcut: String,
}

fn shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Escape)
}

/// Enregistre Ctrl+Alt+Échap et dit s'il répond. Un échec, du plugin ou du raccourci déjà pris
/// par une autre application, est journalisé sans empêcher le démarrage : l'arrêt reste possible
/// depuis le menu de l'icône.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> bool {
    // Géré d'abord : la commande d'état répond même si le plugin ne s'installe pas.
    app.manage(EmergencyShortcut::default());
    if let Err(error) = app.plugin(tauri_plugin_global_shortcut::Builder::new().build()) {
        tracing::error!(%error, "plugin de raccourcis indisponible");
        return false;
    }
    app.state::<EmergencyShortcut>()
        .plugin
        .store(true, Ordering::Release);
    register(app)
}

/// Enregistre Ctrl+Alt+Échap auprès de Windows ; le plugin doit être installé.
fn register<R: Runtime>(app: &AppHandle<R>) -> bool {
    if let Err(error) = app.global_shortcut().on_shortcut(shortcut(), on_shortcut) {
        tracing::warn!(%error, "raccourci d'arrêt d'urgence déjà pris");
        return false;
    }
    app.state::<EmergencyShortcut>()
        .registered
        .store(true, Ordering::Release);
    tracing::info!("raccourci d'arrêt d'urgence enregistré");
    true
}

/// Ce qu'un nouvel essai doit faire, d'après l'état du raccourci.
#[derive(Debug, PartialEq, Eq)]
enum Retry {
    /// Déjà enregistré : rien à faire.
    Done,
    /// Plugin absent : aucun essai possible.
    Impossible,
    Attempt,
}

const fn retry_decision(plugin: bool, registered: bool) -> Retry {
    match (plugin, registered) {
        (_, true) => Retry::Done,
        (false, false) => Retry::Impossible,
        (true, false) => Retry::Attempt,
    }
}

/// Retente l'enregistrement du raccourci s'il avait échoué (l'application qui le tenait a pu
/// le libérer depuis), et met alors à jour le libellé du menu de l'icône.
///
/// Bloquant : l'enregistrement et le libellé attendent le fil principal. À appeler hors du
/// runtime async (`spawn_blocking`).
pub fn retry<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<EmergencyShortcut>() else {
        return;
    };
    let decision = retry_decision(
        state.plugin.load(Ordering::Acquire),
        state.registered.load(Ordering::Acquire),
    );
    match decision {
        Retry::Done => {}
        Retry::Impossible => tracing::debug!("plugin de raccourcis absent : pas de nouvel essai"),
        Retry::Attempt => {
            if state
                .attempting
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return;
            }
            if register(app) {
                crate::tray::refresh_stop_label(app, true);
            }
            state.attempting.store(false, Ordering::Release);
        }
    }
}

fn on_shortcut<R: Runtime>(app: &AppHandle<R>, _shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state == ShortcutState::Pressed {
        trigger(app, "raccourci");
    }
}

/// Lance l'arrêt d'urgence sans bloquer le fil qui l'a déclenché. L'événement part d'abord :
/// l'interface ferme ses boîtes sans attendre le cœur, qui refuse de toute façon une réponse
/// tardive.
pub fn trigger<R: Runtime>(app: &AppHandle<R>, source: &'static str) {
    if let Err(error) = app.emit(EVENT, ()) {
        tracing::warn!(%error, "événement d'arrêt d'urgence non émis");
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Défense : `setup` gère le cœur avant d'installer le raccourci et le menu.
        let Some(core) = app.try_state::<AppCore>() else {
            tracing::warn!("arrêt d'urgence avant l'ouverture de la session");
            return;
        };
        if let Err(error) = core.emergency_stop().await {
            tracing::error!(%error, source, "arrêt d'urgence en échec");
        }
    });
}

/// État du raccourci d'arrêt d'urgence.
#[tauri::command]
pub fn emergency_shortcut_status(state: State<'_, EmergencyShortcut>) -> EmergencyShortcutStatus {
    EmergencyShortcutStatus {
        registered: state.registered.load(Ordering::Acquire),
        shortcut: shortcut().into_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_status_in_camel_case_when_shortcut_registered() {
        // Arrange
        let status = EmergencyShortcutStatus {
            registered: true,
            shortcut: shortcut().into_string(),
        };

        // Act
        let sent = serde_json::to_value(status).expect("état sérialisé");

        // Assert
        assert_eq!(
            sent,
            serde_json::json!({ "registered": true, "shortcut": "control+alt+Escape" })
        );
    }

    #[test]
    fn should_declare_event_when_interface_lists_events() {
        // Arrange
        let constants = include_str!("../../src/constants/IPC_EVENTS.ts");

        // Act
        let declared = constants.contains(&format!("\"{EVENT}\""));

        // Assert
        assert!(declared, "{EVENT} absent de IPC_EVENTS.ts");
    }

    #[test]
    fn should_skip_retry_when_shortcut_already_registered() {
        // Act
        let decision = retry_decision(true, true);

        // Assert
        assert_eq!(decision, Retry::Done);
    }

    #[test]
    fn should_not_attempt_when_plugin_missing() {
        // Act
        let decision = retry_decision(false, false);

        // Assert
        assert_eq!(decision, Retry::Impossible);
    }

    #[test]
    fn should_attempt_when_plugin_present_and_shortcut_missing() {
        // Act
        let decision = retry_decision(true, false);

        // Assert
        assert_eq!(decision, Retry::Attempt);
    }

    #[test]
    fn should_use_ctrl_alt_escape_when_shortcut_built() {
        // Arrange
        let expected: Shortcut = "Ctrl+Alt+Escape".parse().expect("raccourci valide");

        // Act
        let built = shortcut();

        // Assert
        assert_eq!(built, expected);
    }
}
