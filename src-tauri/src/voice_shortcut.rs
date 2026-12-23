//! Ctrl+Alt+N, à maintenir pour parler (ADR-0020). Il n'est pris à Windows que pendant qu'un
//! profil prêt à parler est ouvert : le reste du temps, les autres applications le gardent.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nexus_session::{AppCore, SessionError};
use nexus_voice::MAX_SECONDS;
use tauri::{AppHandle, Manager as _, Runtime};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcut, GlobalShortcutExt as _, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::voice::{Engine, SharedVoice};
use crate::window;

/// Raccourci de la voix : répond-il ?
#[derive(Default)]
pub struct VoiceShortcut {
    registered: AtomicBool,
    /// Touches enfoncées en ce moment.
    held: AtomicBool,
    /// Une seule mise à jour à la fois : deux changements proches ne se croisent pas.
    updating: tokio::sync::Mutex<()>,
}

fn shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN)
}

/// Vrai si le raccourci répond.
pub fn is_registered<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<VoiceShortcut>()
        .registered
        .load(Ordering::Acquire)
}

/// Prend ou rend le raccourci selon le profil ouvert, et libère le modèle quand personne ne peut
/// parler. À appeler après tout changement de profil ou de réglage de la voix.
pub async fn sync<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<VoiceShortcut>();
    let _turn = state.updating.lock().await;
    let voice = Arc::clone(&app.state::<SharedVoice>());
    let ready = match app
        .state::<AppCore>()
        .voice_ready(Arc::new(Engine(Arc::clone(&voice))))
        .await
    {
        Ok(ready) => ready,
        Err(error) => {
            tracing::warn!(%error, "état de la voix illisible : raccourci rendu");
            false
        }
    };
    let app = app.clone();
    // L'enregistrement attend le fil principal, et libérer le modèle attend une écriture en cours.
    let updated = tauri::async_runtime::spawn_blocking(move || {
        apply(&app, ready);
        if !ready {
            voice.unload();
        }
    });
    if let Err(error) = updated.await {
        tracing::error!(%error, "raccourci de la voix non mis à jour");
    }
}

fn apply<R: Runtime>(app: &AppHandle<R>, ready: bool) {
    if is_registered(app) == ready {
        return;
    }
    let Some(shortcuts) = app.try_state::<GlobalShortcut<R>>() else {
        tracing::warn!("plugin de raccourcis absent : la voix ne garde que son bouton");
        return;
    };
    let changed = if ready {
        shortcuts.on_shortcut(shortcut(), on_shortcut)
    } else {
        app.global_shortcut().unregister(shortcut())
    };
    if let Err(error) = changed {
        tracing::warn!(%error, ready, "raccourci de la voix non changé");
        return;
    }
    app.state::<VoiceShortcut>()
        .registered
        .store(ready, Ordering::Release);
}

fn on_shortcut<R: Runtime>(app: &AppHandle<R>, _shortcut: &Shortcut, event: ShortcutEvent) {
    let app = app.clone();
    let held = event.state == ShortcutState::Pressed;
    app.state::<VoiceShortcut>()
        .held
        .store(held, Ordering::Release);
    match event.state {
        ShortcutState::Pressed => {
            // La fenêtre montre que le micro est ouvert, puis la réponse écrite.
            window::reveal_main(&app);
            tauri::async_runtime::spawn(async move {
                if let Err(error) = start_held(&app).await {
                    tracing::warn!(%error, "écoute non commencée");
                }
            });
        }
        ShortcutState::Released => {
            tauri::async_runtime::spawn(async move {
                if let Err(error) = app.state::<AppCore>().finish_listening(None).await {
                    tracing::warn!(%error, "écoute non terminée");
                }
            });
        }
    }
}

/// Écoute tant que les touches sont enfoncées. Relâchées avant que l'écoute ne commence, elles n'ont
/// rien eu à fermer : le micro se ferme donc ici.
async fn start_held<R: Runtime>(app: &AppHandle<R>) -> Result<(), SessionError> {
    let Some(id) = start(app).await? else {
        return Ok(());
    };
    if !app.state::<VoiceShortcut>().held.load(Ordering::Acquire) {
        app.state::<AppCore>().finish_listening(Some(id)).await?;
    }
    Ok(())
}

/// Ouvre le micro, et le ferme de lui-même après [`MAX_SECONDS`]. Rend le numéro de l'écoute.
pub async fn start<R: Runtime>(app: &AppHandle<R>) -> Result<Option<u64>, SessionError> {
    let engine = Arc::new(Engine(Arc::clone(&app.state::<SharedVoice>())));
    let Some(id) = app.state::<AppCore>().start_listening(engine).await? else {
        return Ok(None);
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(u64::from(MAX_SECONDS))).await;
        if let Err(error) = app.state::<AppCore>().expire_listening(id).await {
            tracing::debug!(%error, "durée maximale atteinte sans écoute à fermer");
        }
    });
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_use_ctrl_alt_n_when_shortcut_built() {
        // Arrange
        let expected: Shortcut = "Ctrl+Alt+N".parse().expect("raccourci valide");

        // Act
        let built = shortcut();

        // Assert
        assert_eq!(built, expected);
    }
}
