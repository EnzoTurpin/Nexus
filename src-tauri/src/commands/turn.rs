//! Commandes des tours : envoi en continu, annulation, confirmation, nouvelle conversation et
//! historique de la conversation ouverte.

use std::sync::Arc;

use nexus_session::ipc::{HistoryEntryDto, IpcError, TurnEventDto, TurnOutcomeDto};
use nexus_session::{AppCore, EventSink};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use super::voice::engine;
use crate::window;

/// Envoie `text` ; les événements du tour arrivent par `on_event`, propre à cet appel. `dictated` : le
/// message a été dicté, et NEXUS lit sa réponse si le profil le veut.
#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    core: State<'_, AppCore>,
    text: String,
    dictated: bool,
    on_event: Channel<TurnEventDto>,
) -> Result<TurnOutcomeDto, IpcError> {
    let revealed = app.clone();
    let sink: EventSink = Arc::new(move |event| {
        // Dictée fenêtre fermée, la demande d'accord expirerait sans que personne ne la voie.
        if dictated && matches!(event, TurnEventDto::ConfirmationRequested { .. }) {
            window::show_main_quietly(&revealed);
        }
        if let Err(error) = on_event.send(event) {
            tracing::debug!(%error, "événement du tour non transmis à l'interface");
        }
    });
    let outcome = if dictated {
        core.send_dictated_message(&text, engine(&app), sink).await
    } else {
        core.send_message(&text, sink).await
    };
    Ok(outcome?)
}

#[tauri::command]
pub async fn cancel_turn(core: State<'_, AppCore>) -> Result<bool, IpcError> {
    Ok(core.cancel_turn().await?)
}

#[tauri::command]
pub async fn answer_confirmation(
    core: State<'_, AppCore>,
    id: u32,
    approved: bool,
) -> Result<(), IpcError> {
    Ok(core.answer_confirmation(id, approved).await?)
}

#[tauri::command]
pub async fn new_conversation(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.new_conversation().await?)
}

#[tauri::command]
pub async fn conversation_history(
    core: State<'_, AppCore>,
) -> Result<Vec<HistoryEntryDto>, IpcError> {
    Ok(core.conversation_history().await?)
}
