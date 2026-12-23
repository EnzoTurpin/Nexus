//! Commandes de la voix (ADR-0020). Le son ne passe jamais par l'interface, qui ne reçoit que
//! les étapes d'une écoute et le texte entendu.

use std::sync::Arc;

use nexus_session::ipc::{IpcError, VoiceEventDto, VoiceStatusDto};
use nexus_session::{AppCore, VoiceEngine, VoiceSink};
use secrecy::SecretString;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager as _, State};

use crate::labels;
use crate::voice::{Engine, SharedVoice};
use crate::voice_shortcut;

pub fn engine(app: &AppHandle) -> Arc<dyn VoiceEngine> {
    Arc::new(Engine(Arc::clone(&app.state::<SharedVoice>())))
}

#[tauri::command]
pub async fn voice_status(
    app: AppHandle,
    core: State<'_, AppCore>,
) -> Result<VoiceStatusDto, IpcError> {
    let shortcut = voice_shortcut::is_registered(&app);
    Ok(core.voice_status(engine(&app), shortcut).await?)
}

/// Active ou coupe la voix, PIN redemandé.
#[tauri::command]
pub async fn set_voice_enabled(
    app: AppHandle,
    core: State<'_, AppCore>,
    pin: Option<SecretString>,
    enabled: bool,
) -> Result<(), IpcError> {
    core.set_voice_enabled(pin, enabled).await?;
    voice_shortcut::sync(&app).await;
    Ok(())
}

/// Télécharge les modèles ; répond une fois fini. L'avancement se lit dans `voice_status`.
#[tauri::command]
pub async fn install_voice(app: AppHandle, core: State<'_, AppCore>) -> Result<(), IpcError> {
    let installed = core.install_voice(engine(&app)).await;
    voice_shortcut::sync(&app).await;
    Ok(installed?)
}

#[tauri::command]
pub async fn cancel_voice_installation(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.cancel_voice_installation()?)
}

/// Envoie les étapes de chaque écoute par `on_event`, qu'elle vienne du bouton ou du raccourci.
#[tauri::command]
pub async fn watch_voice(
    core: State<'_, AppCore>,
    on_event: Channel<VoiceEventDto>,
) -> Result<(), IpcError> {
    let sink: VoiceSink = Arc::new(move |event| {
        if let Err(error) = on_event.send(event) {
            tracing::debug!(%error, "étape de l'écoute non transmise à l'interface");
        }
    });
    Ok(core.watch_voice(sink).await?)
}

/// Choisit la voix du profil ouvert, et si NEXUS lit ses réponses.
#[tauri::command]
pub async fn set_speech(
    core: State<'_, AppCore>,
    enabled: bool,
    voice: u8,
) -> Result<(), IpcError> {
    Ok(core.set_speech(enabled, voice).await?)
}

/// Fait entendre une voix. La phrase vient d'ici : la fenêtre ne choisit pas ce qui est dit.
#[tauri::command]
pub async fn preview_voice(
    app: AppHandle,
    core: State<'_, AppCore>,
    voice: u8,
) -> Result<(), IpcError> {
    Ok(core
        .preview_voice(engine(&app), voice, labels::VOICE_SAMPLE)
        .await?)
}

/// Fait taire NEXUS.
#[tauri::command]
pub async fn stop_speaking(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.stop_speaking().await?)
}

/// Active ou coupe l'appel « Nexus », PIN redemandé : il laisse le micro ouvert.
#[tauri::command]
pub async fn set_wake_enabled(
    core: State<'_, AppCore>,
    pin: Option<SecretString>,
    enabled: bool,
) -> Result<(), IpcError> {
    Ok(core.set_wake_enabled(pin, enabled).await?)
}

/// Ferme le micro de l'appel « Nexus » jusqu'à ce que l'utilisateur le rouvre, ou le rouvre.
#[tauri::command]
pub async fn pause_waking(core: State<'_, AppCore>, paused: bool) -> Result<(), IpcError> {
    Ok(core.pause_waking(paused).await?)
}

#[tauri::command]
pub async fn start_listening(app: AppHandle) -> Result<(), IpcError> {
    voice_shortcut::start(&app).await?;
    Ok(())
}

#[tauri::command]
pub async fn finish_listening(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.finish_listening(None).await?)
}

#[tauri::command]
pub async fn cancel_listening(core: State<'_, AppCore>) -> Result<(), IpcError> {
    Ok(core.cancel_listening().await?)
}
