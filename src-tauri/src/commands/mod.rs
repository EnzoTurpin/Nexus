//! Commandes appelables depuis l'interface (`src/constants/IPC_COMMANDS.ts`).
//!
//! Chacune délègue à `nexus-session` (ADR-0014) et ne rend qu'un code d'erreur stable. Aucun
//! argument n'est journalisé : certains portent le PIN ou la clé d'API.

pub mod api_key;
pub mod apps;
pub mod autostart;
pub mod backup;
pub mod day;
pub mod folders;
pub mod links;
pub mod memories;
pub mod profile;
pub mod reminders;
pub mod routines;
pub mod turn;
pub mod voice;

use tauri::{AppHandle, Runtime};

/// Version de NEXUS, telle que déclarée dans Cargo.toml.
#[tauri::command]
pub fn app_version<R: Runtime>(app: AppHandle<R>) -> String {
    app.package_info().version.to_string()
}

/// Noms de toutes les commandes, dans l'ordre de `IPC_COMMANDS.ts`.
#[cfg(test)]
pub const NAMES: &[&str] = &[
    "app_version",
    "list_profiles",
    "create_profile",
    "unlock_profile",
    "lock_profile",
    "active_profile",
    "profile_settings",
    "update_profile_settings",
    "set_pin",
    "clear_pin",
    "reset_pin",
    "send_message",
    "cancel_turn",
    "answer_confirmation",
    "new_conversation",
    "conversation_history",
    "missed_reminders",
    "acknowledge_missed_reminders",
    "day_summary",
    "monthly_usage",
    "api_key_status",
    "set_api_key",
    "delete_api_key",
    "applications",
    "set_blocked_applications",
    "controllable_applications",
    "set_controlled_applications",
    "refused_sites",
    "set_refused_sites",
    "memories",
    "correct_memory",
    "forget_memory",
    "routines",
    "add_routine",
    "set_routine_active",
    "delete_routine",
    "dismiss_routines",
    "run_routine",
    "allowed_folders",
    "add_folder",
    "remove_folder",
    "open_link",
    "autostart_status",
    "set_autostart",
    "backup_status",
    "choose_backup_folder",
    "forget_backup_folder",
    "profile_backups",
    "restore_profile",
    "voice_status",
    "set_voice_enabled",
    "install_voice",
    "cancel_voice_installation",
    "watch_voice",
    "set_speech",
    "preview_voice",
    "stop_speaking",
    "set_wake_enabled",
    "pause_waking",
    "start_listening",
    "finish_listening",
    "cancel_listening",
    "emergency_shortcut_status",
];

#[cfg(test)]
mod tests {
    use super::NAMES;

    #[test]
    fn should_declare_every_command_when_interface_lists_them() {
        // Arrange
        let constants = include_str!("../../../src/constants/IPC_COMMANDS.ts");

        // Act
        let missing: Vec<&str> = NAMES
            .iter()
            .copied()
            .filter(|name| !constants.contains(&format!("\"{name}\"")))
            .collect();

        // Assert
        assert!(
            missing.is_empty(),
            "absentes de IPC_COMMANDS.ts : {missing:?}"
        );
    }
}
