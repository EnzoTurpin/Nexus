//! Commandes des profils, du PIN et des réglages.

use nexus_session::AppCore;
use nexus_session::ipc::{
    ActiveProfile, IpcError, MonthlyUsageDto, ProfileSettings, ProfileSettingsInput, ProfileSummary,
};
use secrecy::SecretString;
use tauri::{AppHandle, State};

use crate::{emergency, voice_shortcut};

#[tauri::command]
pub async fn list_profiles(core: State<'_, AppCore>) -> Result<Vec<ProfileSummary>, IpcError> {
    Ok(core.list_profiles().await?)
}

#[tauri::command]
pub async fn create_profile(
    core: State<'_, AppCore>,
    id: String,
    display_name: String,
    pin: Option<SecretString>,
) -> Result<ProfileSummary, IpcError> {
    Ok(core.create_profile(&id, &display_name, pin).await?)
}

#[tauri::command]
pub async fn unlock_profile(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    pin: Option<SecretString>,
) -> Result<ActiveProfile, IpcError> {
    let profile = core.unlock_profile(&id, pin).await?;
    // Le raccourci pris au démarrage a pu être libéré depuis (roadmap, étape 4c). L'essai attend
    // le fil principal : il se fait hors du runtime async, avant la réponse, pour que l'interface
    // relise un état à jour.
    let retried = app.clone();
    let retry = tauri::async_runtime::spawn_blocking(move || emergency::retry(&retried));
    if let Err(error) = retry.await {
        tracing::error!(%error, "nouvel essai du raccourci d'arrêt interrompu");
    }
    voice_shortcut::sync(&app).await;
    Ok(profile)
}

#[tauri::command]
pub async fn lock_profile(app: AppHandle, core: State<'_, AppCore>) -> Result<(), IpcError> {
    let locked = core.lock_profile().await;
    // Même après un échec : le raccourci suit l'état réel de la session.
    voice_shortcut::sync(&app).await;
    Ok(locked?)
}

#[tauri::command]
pub async fn active_profile(core: State<'_, AppCore>) -> Result<Option<ActiveProfile>, IpcError> {
    Ok(core.active_profile().await?)
}

#[tauri::command]
pub async fn monthly_usage(core: State<'_, AppCore>) -> Result<MonthlyUsageDto, IpcError> {
    Ok(core.monthly_usage().await?)
}

#[tauri::command]
pub async fn profile_settings(core: State<'_, AppCore>) -> Result<ProfileSettings, IpcError> {
    Ok(core.profile_settings().await?)
}

#[tauri::command]
pub async fn update_profile_settings(
    core: State<'_, AppCore>,
    pin: Option<SecretString>,
    settings: ProfileSettingsInput,
) -> Result<ProfileSettings, IpcError> {
    Ok(core.update_profile_settings(pin, settings).await?)
}

#[tauri::command]
pub async fn set_pin(
    core: State<'_, AppCore>,
    current_pin: Option<SecretString>,
    new_pin: SecretString,
) -> Result<(), IpcError> {
    Ok(core.set_pin(current_pin, new_pin).await?)
}

#[tauri::command]
pub async fn clear_pin(
    core: State<'_, AppCore>,
    current_pin: Option<SecretString>,
) -> Result<(), IpcError> {
    Ok(core.clear_pin(current_pin).await?)
}

#[tauri::command]
pub async fn reset_pin(
    core: State<'_, AppCore>,
    target_id: String,
    pin: Option<SecretString>,
) -> Result<(), IpcError> {
    Ok(core.reset_pin(&target_id, pin).await?)
}
