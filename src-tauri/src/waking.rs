//! Entretien de l'appel « Nexus » (ADR-0020, D13) : ouvre et ferme le micro selon ce qui se passe, et le
//! montre sur l'icône de la zone de notification, seul témoin quand la fenêtre est fermée.

use std::sync::Arc;
use std::time::Duration;

use nexus_session::ipc::WakeStateDto;
use nexus_session::{AppCore, SessionError};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::voice::{Engine, SharedVoice};
use crate::{labels, tray};

/// Temps entre deux passages : Windows verrouillé, le micro se ferme au passage suivant.
const PACE: Duration = Duration::from_millis(300);

/// Entretient l'appel pendant toute la vie de l'application.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut shown = None;
        loop {
            tokio::time::sleep(PACE).await;
            let state = match tend(&app).await {
                Ok(state) => state,
                Err(error) => {
                    tracing::error!(%error, "appel par le nom non entretenu");
                    continue;
                }
            };
            if state != shown {
                match show(&app, state).await {
                    Ok(()) => shown = state,
                    // Sans témoin, pas de micro : l'utilisateur le rouvrira s'il le veut.
                    Err(error) if tray::is_open(state) => {
                        tracing::error!(%error, "micro fermé : son témoin ne s'affiche pas");
                        pause(&app, true).await;
                    }
                    Err(error) => {
                        tracing::error!(%error, "icône non mise à jour");
                        shown = state;
                    }
                }
            }
        }
    });
}

async fn tend<R: Runtime>(app: &AppHandle<R>) -> Result<Option<WakeStateDto>, SessionError> {
    let engine = Arc::new(Engine(Arc::clone(&app.state::<SharedVoice>())));
    app.state::<AppCore>()
        .tend_waking(engine, nexus_windows::is_away(), labels::VOICE_CALLED)
        .await
}

async fn show<R: Runtime>(app: &AppHandle<R>, state: Option<WakeStateDto>) -> tauri::Result<()> {
    let app = app.clone();
    // L'icône attend le fil principal.
    tauri::async_runtime::spawn_blocking(move || tray::show_waking(&app, state)).await?
}

async fn pause<R: Runtime>(app: &AppHandle<R>, paused: bool) {
    if let Err(error) = app.state::<AppCore>().pause_waking(paused).await {
        tracing::error!(%error, paused, "appel par le nom non changé");
    }
}

/// Suspend l'attente si elle est en cours, la reprend sinon.
pub fn toggle<R: Runtime>(app: &AppHandle<R>, paused: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { pause(&app, paused).await });
}
