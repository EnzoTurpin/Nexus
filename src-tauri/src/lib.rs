//! Application de bureau NEXUS : fenêtre principale, icône de notification et journaux.

mod apps;
mod autostart;
mod backups;
mod commands;
mod control;
mod disk;
mod documents;
mod emergency;
mod folders;
mod install;
mod labels;
mod links;
mod logging;
mod notifier;
mod screen;
#[cfg(test)]
mod security_guard;
mod toast;
mod tray;
mod voice;
mod voice_shortcut;
mod waking;
mod window;

use std::sync::Arc;
use std::time::Duration;

use nexus_core::SystemClock;
use nexus_session::{AppCore, Computer, KeyVault, app_launcher, file_library, window_pilot};
use tauri::{App, Manager as _, RunEvent};

pub use documents::{IsolatedReader, read_document};

/// Démarre NEXUS et rend la main quand l'application se termine.
///
/// # Errors
///
/// Renvoie une erreur si Tauri ne peut pas construire l'application, par exemple quand les
/// journaux ou l'icône de notification ne peuvent pas être créés.
pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        // Premier plugin enregistré : un second lancement est intercepté avant toute initialisation.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !autostart::starts_hidden(args) {
                window::reveal_main(app);
            }
        }))
        // Aucune permission n'est accordée à la fenêtre : seul Rust ouvre une boîte de dialogue.
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .on_window_event(|window, event| {
            window::stop_voice_when_hidden(window, event);
            window::hide_on_close(window, event);
        })
        .on_page_load(window::stop_voice_on_reload)
        .invoke_handler(handler())
        .build(tauri::generate_context!())?;

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            stop_turn(handle);
            logging::flush(handle);
        }
    });
    Ok(())
}

/// Commandes que la fenêtre peut appeler (`commands::NAMES`).
#[allow(clippy::too_many_lines, reason = "une ligne par commande")]
fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::app_version,
        commands::profile::list_profiles,
        commands::profile::create_profile,
        commands::profile::unlock_profile,
        commands::profile::lock_profile,
        commands::profile::active_profile,
        commands::profile::profile_settings,
        commands::profile::update_profile_settings,
        commands::profile::set_pin,
        commands::profile::clear_pin,
        commands::profile::reset_pin,
        commands::turn::send_message,
        commands::turn::cancel_turn,
        commands::turn::answer_confirmation,
        commands::turn::new_conversation,
        commands::turn::conversation_history,
        commands::reminders::missed_reminders,
        commands::reminders::acknowledge_missed_reminders,
        commands::day::day_summary,
        commands::profile::monthly_usage,
        commands::api_key::api_key_status,
        commands::api_key::set_api_key,
        commands::api_key::delete_api_key,
        commands::apps::applications,
        commands::apps::set_blocked_applications,
        commands::apps::controllable_applications,
        commands::apps::set_controlled_applications,
        commands::apps::refused_sites,
        commands::apps::set_refused_sites,
        commands::memories::memories,
        commands::memories::correct_memory,
        commands::memories::forget_memory,
        commands::routines::routines,
        commands::routines::add_routine,
        commands::routines::set_routine_active,
        commands::routines::delete_routine,
        commands::routines::dismiss_routines,
        commands::routines::run_routine,
        commands::folders::allowed_folders,
        commands::folders::add_folder,
        commands::folders::remove_folder,
        commands::links::open_link,
        commands::autostart::autostart_status,
        commands::autostart::set_autostart,
        commands::backup::backup_status,
        commands::backup::choose_backup_folder,
        commands::backup::forget_backup_folder,
        commands::backup::profile_backups,
        commands::backup::restore_profile,
        commands::voice::voice_status,
        commands::voice::set_voice_enabled,
        commands::voice::install_voice,
        commands::voice::cancel_voice_installation,
        commands::voice::watch_voice,
        commands::voice::set_speech,
        commands::voice::preview_voice,
        commands::voice::stop_speaking,
        commands::voice::set_wake_enabled,
        commands::voice::pause_waking,
        commands::voice::start_listening,
        commands::voice::finish_listening,
        commands::voice::cancel_listening,
        emergency::emergency_shortcut_status,
    ]
}

/// Prépare les journaux, le cœur, les rappels, le démarrage avec Windows, l'arrêt d'urgence et
/// l'icône, puis montre la fenêtre.
fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let guard = logging::init(app.handle())?;
    app.manage(guard);
    let catalog: apps::SharedCatalog = Arc::new(apps::WindowsApps);
    let folders: folders::SharedFolders = Arc::new(folders::WindowsFolders(app.handle().clone()));
    let computer = Computer {
        apps: app_launcher(Arc::clone(&catalog)),
        files: file_library(
            Arc::clone(&folders),
            Arc::new(disk::WindowsDisk),
            Arc::new(IsolatedReader::installed()?),
        ),
        screen: Arc::new(screen::WindowsScreen),
        windows: window_pilot(
            Arc::clone(&catalog),
            Arc::new(control::WindowsDesk::new(app.handle())),
        ),
    };
    app.manage(open_core(app, computer)?);
    app.manage(catalog);
    app.manage(folders);
    app.manage(voice::LocalVoice::shared(&app.path().app_local_data_dir()?));
    app.manage(voice_shortcut::VoiceShortcut::default());
    notifier::start(app.handle());
    backups::start(app.handle());
    autostart::install(app.handle());
    let shortcut = emergency::install(app.handle());
    tray::install(app.handle(), shortcut)?;
    waking::start(app.handle());
    // La fenêtre naît masquée : lancée par Windows, elle attend un clic sur l'icône.
    if !autostart::starts_hidden(std::env::args()) {
        window::reveal_main(app.handle());
    }
    tracing::info!(version = %app.package_info().version, "NEXUS a démarré");
    Ok(())
}

/// Ouvre l'état de l'application : registre des profils dans le dossier de données, clé d'API
/// dans le Gestionnaire d'identifiants.
fn open_core(app: &App, computer: Computer) -> Result<AppCore, Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let vault = KeyVault::windows()?;
    let core = AppCore::open(
        &data_dir,
        vault,
        Arc::new(SystemClock),
        AppCore::real_agents(computer),
    )?;
    Ok(core)
}

/// Délai laissé au tour annulé pour enregistrer son coût estimé avant la sortie.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// Verrouille le profil à la fermeture : le tour en cours est annulé puis attendu, pour que son
/// coût estimé soit enregistré (ADR-0004), dans la limite de [`EXIT_GRACE`].
fn stop_turn<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) {
    let Some(core) = handle.try_state::<AppCore>() else {
        return;
    };
    let closing = tokio::time::timeout(EXIT_GRACE, core.lock_profile());
    match tauri::async_runtime::block_on(closing) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "profil non verrouillé à la fermeture"),
        Err(_elapsed) => tracing::warn!("tour toujours en cours à la fermeture"),
    }
    // Hors du délai : aucun texte de rappel ne reste dans Windows après la sortie.
    tauri::async_runtime::block_on(core.clear_all_notices());
}
