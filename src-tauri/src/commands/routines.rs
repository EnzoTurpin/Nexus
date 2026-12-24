//! Commandes des routines du profil ouvert (ADR-0025).

use std::sync::Arc;

use nexus_session::ipc::{IpcError, RoutineDto, RoutineInput, TurnEventDto, TurnOutcomeDto};
use nexus_session::{AppCore, EventSink};
use secrecy::SecretString;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::window;

#[tauri::command]
pub async fn routines(core: State<'_, AppCore>) -> Result<Vec<RoutineDto>, IpcError> {
    Ok(core.routines().await?)
}

#[tauri::command]
pub async fn add_routine(
    core: State<'_, AppCore>,
    pin: Option<SecretString>,
    routine: RoutineInput,
) -> Result<Vec<RoutineDto>, IpcError> {
    Ok(core.add_routine(pin, routine).await?)
}

#[tauri::command]
pub async fn set_routine_active(
    core: State<'_, AppCore>,
    id: i64,
    active: bool,
) -> Result<Vec<RoutineDto>, IpcError> {
    Ok(core.set_routine_active(id, active).await?)
}

#[tauri::command]
pub async fn delete_routine(
    core: State<'_, AppCore>,
    id: i64,
) -> Result<Vec<RoutineDto>, IpcError> {
    Ok(core.delete_routine(id).await?)
}

#[tauri::command]
pub async fn dismiss_routines(
    core: State<'_, AppCore>,
    ids: Vec<i64>,
) -> Result<Vec<RoutineDto>, IpcError> {
    Ok(core.dismiss_routines(ids).await?)
}

/// Exécute une routine ; ses événements arrivent par `on_event`, comme ceux d'un message. Une demande
/// d'accord montre la fenêtre, sans prendre la main.
#[tauri::command]
pub async fn run_routine(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: i64,
    on_event: Channel<TurnEventDto>,
) -> Result<TurnOutcomeDto, IpcError> {
    let sink: EventSink = Arc::new(move |event| {
        if matches!(event, TurnEventDto::ConfirmationRequested { .. }) {
            window::show_main_quietly(&app);
        }
        if let Err(error) = on_event.send(event) {
            tracing::debug!(%error, "événement de la routine non transmis à l'interface");
        }
    });
    Ok(core.run_routine(id, sink).await?)
}
