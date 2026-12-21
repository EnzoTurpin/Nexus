//! Inscription de NEXUS au démarrage de la session Windows (ADR-0016), appelée seulement depuis
//! Rust. Elle n'est écrite que pour l'utilisateur courant, même en administrateur ; la crate lit
//! et retire en plus une entrée du même nom posée par un tiers pour tous les comptes.

use std::sync::Arc;

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use nexus_session::{AppCore, Autostart, AutostartError};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::install;

/// Argument du lancement automatique : NEXUS reste dans la zone de notification.
const HIDDEN_ARG: &str = "--hidden";
/// Nom de l'inscription : celui du produit, que le désinstalleur retire.
const ENTRY_NAME: &str = "NEXUS";

/// Inscription partagée avec les commandes.
pub type SharedAutostart = Arc<dyn Autostart>;

/// Vrai si `args` vient du lancement automatique.
pub fn starts_hidden(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|arg| arg == HIDDEN_ARG)
}

/// Prépare l'inscription pour les commandes, et l'active d'office au premier lancement. Un échec
/// rend seulement ce réglage indisponible : NEXUS démarre quand même.
pub fn install<R: Runtime>(app: &AppHandle<R>) {
    let entry = if install::is_installed() {
        current_entry()
    } else {
        None
    };
    let autostart: SharedAutostart = Arc::new(WindowsAutostart { entry });
    app.manage(Arc::clone(&autostart));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(core) = app.try_state::<AppCore>() else {
            tracing::error!("démarrage avec Windows non réglé : cœur absent");
            return;
        };
        if let Err(error) = core.apply_default_autostart(autostart).await {
            tracing::warn!(%error, "démarrage avec Windows non activé");
        }
    });
}

/// Inscription de l'exécutable courant. L'erreur n'est pas journalisée en détail : elle peut
/// citer un chemin qui contient le nom de l'utilisateur.
fn current_entry() -> Option<AutoLaunch> {
    let Ok(exe) = tauri::utils::platform::current_exe() else {
        tracing::warn!("démarrage avec Windows indisponible : chemin inconnu");
        return None;
    };
    let Ok(entry) = entry(&plain_path(&exe.display().to_string())) else {
        tracing::warn!("démarrage avec Windows indisponible : chemin refusé");
        return None;
    };
    Some(entry)
}

/// Chemin sans le préfixe `\\?\` que Tauri ajoute en le résolvant : Windows n'accepte pas partout
/// cette forme dans une commande de démarrage. Un chemin réseau garde la sienne.
fn plain_path(exe: &str) -> String {
    match exe.strip_prefix(r"\\?\") {
        Some(plain) if !plain.starts_with("UNC") => plain.to_owned(),
        _ => exe.to_owned(),
    }
}

fn entry(exe: &str) -> auto_launch::Result<AutoLaunch> {
    AutoLaunchBuilder::new()
        .set_app_name(ENTRY_NAME)
        .set_app_path(exe)
        .set_args(&[HIDDEN_ARG])
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
}

/// Inscription de l'application installée ; vide, le réglage est indisponible.
struct WindowsAutostart {
    entry: Option<AutoLaunch>,
}

impl Autostart for WindowsAutostart {
    fn is_available(&self) -> bool {
        self.entry.is_some()
    }

    fn is_enabled(&self) -> Result<bool, AutostartError> {
        let entry = self.entry.as_ref().ok_or(AutostartError)?;
        entry.is_enabled().map_err(|error| refused(&error))
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError> {
        let entry = self.entry.as_ref().ok_or(AutostartError)?;
        let changed = if enabled {
            entry.enable()
        } else {
            entry.disable()
        };
        changed.map_err(|error| refused(&error))
    }
}

/// Ne journalise que la nature de l'erreur : son texte pourrait citer un chemin de l'utilisateur.
fn refused(error: &auto_launch::Error) -> AutostartError {
    let kind = match error {
        auto_launch::Error::Io(error) => Some(error.kind()),
        _ => None,
    };
    tracing::warn!(?kind, "démarrage avec Windows refusé par le système");
    AutostartError
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_start_hidden_when_launched_by_windows() {
        // Arrange
        let args = ["nexus.exe", "--hidden"].map(str::to_owned);

        // Act
        let hidden = starts_hidden(args);

        // Assert
        assert!(hidden);
    }

    #[test]
    fn should_show_window_when_launched_by_user() {
        // Arrange
        let args = ["nexus.exe"].map(str::to_owned);

        // Act
        let hidden = starts_hidden(args);

        // Assert
        assert!(!hidden);
    }

    #[test]
    fn should_remove_verbatim_prefix_when_path_is_local() {
        // Act
        let path = plain_path(r"\\?\C:\NEXUS\nexus.exe");

        // Assert
        assert_eq!(path, r"C:\NEXUS\nexus.exe");
    }

    #[test]
    fn should_keep_path_when_verbatim_network_share() {
        // Act
        let path = plain_path(r"\\?\UNC\serveur\NEXUS\nexus.exe");

        // Assert
        assert_eq!(path, r"\\?\UNC\serveur\NEXUS\nexus.exe");
    }

    #[test]
    fn should_match_uninstaller_entry_when_product_name_read() {
        // Arrange
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("configuration lue");

        // Act
        let entry = entry("C:/NEXUS/nexus.exe").expect("inscription préparée");

        // Assert
        assert_eq!(config["productName"], entry.get_app_name());
    }
}
