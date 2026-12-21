//! Icône de la zone de notification, avec son menu « Ouvrir NEXUS » / « Arrêt d'urgence » /
//! « Quitter ».

use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::{emergency, labels, window};

const TRAY_ID: &str = "nexus";
const MENU_OPEN: &str = "open";
const MENU_STOP: &str = "emergency-stop";
const MENU_QUIT: &str = "quit";

/// Action associée à un élément du menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Open,
    EmergencyStop,
    Quit,
}

impl MenuAction {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            MENU_OPEN => Some(Self::Open),
            MENU_STOP => Some(Self::EmergencyStop),
            MENU_QUIT => Some(Self::Quit),
            _ => None,
        }
    }
}

/// Crée l'icône de notification et son menu ; `shortcut` dit si le raccourci d'arrêt répond,
/// pour que le menu ne l'annonce qu'à ce moment-là.
///
/// # Errors
///
/// Renvoie une erreur si Windows refuse de créer le menu ou l'icône.
pub fn install<R: Runtime>(app: &AppHandle<R>, shortcut: bool) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, labels::TRAY_OPEN, true, None::<&str>)?;
    let stop = MenuItem::with_id(app, MENU_STOP, stop_label(shortcut), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, labels::TRAY_QUIT, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &stop, &quit])?;
    app.manage(StopItem(stop));

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(labels::TRAY_TOOLTIP)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(on_tray_icon_event);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else {
        tracing::warn!("icône de l'application absente : l'icône de notification sera vide");
    }
    builder.build(app)?;
    Ok(())
}

/// Élément « Arrêt d'urgence » du menu, gardé pour changer son libellé.
struct StopItem<R: Runtime>(MenuItem<R>);

/// Met à jour le libellé de l'arrêt d'urgence quand le raccourci se met à répondre.
pub fn refresh_stop_label<R: Runtime>(app: &AppHandle<R>, shortcut: bool) {
    let Some(item) = app.try_state::<StopItem<R>>() else {
        tracing::warn!("menu de l'icône absent : libellé d'arrêt non mis à jour");
        return;
    };
    if let Err(error) = item.0.set_text(stop_label(shortcut)) {
        tracing::warn!(%error, "libellé d'arrêt d'urgence non mis à jour");
    }
}

/// Le menu n'annonce le raccourci que s'il répond.
const fn stop_label(shortcut: bool) -> &'static str {
    if shortcut {
        labels::TRAY_EMERGENCY_STOP_SHORTCUT
    } else {
        labels::TRAY_EMERGENCY_STOP
    }
}

fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id: &str = event.id().as_ref();
    match MenuAction::from_id(id) {
        Some(MenuAction::Open) => window::reveal_main(app),
        Some(MenuAction::EmergencyStop) => emergency::trigger(app, "menu"),
        Some(MenuAction::Quit) => {
            tracing::info!("arrêt demandé depuis la zone de notification");
            app.exit(0);
        }
        None => tracing::warn!(id, "élément de menu inconnu"),
    }
}

fn on_tray_icon_event<R: Runtime>(tray: &TrayIcon<R>, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        window::reveal_main(tray.app_handle());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_return_open_when_the_id_is_the_open_item() {
        // Arrange
        let id = MENU_OPEN;

        // Act
        let action = MenuAction::from_id(id);

        // Assert
        assert_eq!(action, Some(MenuAction::Open));
    }

    #[test]
    fn should_return_emergency_stop_when_the_id_is_the_stop_item() {
        // Arrange
        let id = MENU_STOP;

        // Act
        let action = MenuAction::from_id(id);

        // Assert
        assert_eq!(action, Some(MenuAction::EmergencyStop));
    }

    #[test]
    fn should_name_shortcut_in_menu_when_shortcut_registered() {
        // Arrange
        let registered = true;

        // Act
        let label = stop_label(registered);

        // Assert
        assert_eq!(label, labels::TRAY_EMERGENCY_STOP_SHORTCUT);
    }

    #[test]
    fn should_omit_shortcut_from_menu_when_shortcut_taken() {
        // Arrange
        let registered = false;

        // Act
        let label = stop_label(registered);

        // Assert
        assert_eq!(label, labels::TRAY_EMERGENCY_STOP);
    }

    #[test]
    fn should_return_quit_when_the_id_is_the_quit_item() {
        // Arrange
        let id = MENU_QUIT;

        // Act
        let action = MenuAction::from_id(id);

        // Assert
        assert_eq!(action, Some(MenuAction::Quit));
    }

    #[test]
    fn should_return_none_when_the_id_is_unknown() {
        // Arrange
        let id = "inconnu";

        // Act
        let action = MenuAction::from_id(id);

        // Assert
        assert_eq!(action, None);
    }
}
