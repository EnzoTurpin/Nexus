//! Icône de la zone de notification, avec son menu « Ouvrir NEXUS » / « Quitter ».

use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

use crate::{labels, window};

const TRAY_ID: &str = "nexus";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";

/// Action associée à un élément du menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Open,
    Quit,
}

impl MenuAction {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            MENU_OPEN => Some(Self::Open),
            MENU_QUIT => Some(Self::Quit),
            _ => None,
        }
    }
}

/// Crée l'icône de notification et son menu.
///
/// # Errors
///
/// Renvoie une erreur si Windows refuse de créer le menu ou l'icône.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, labels::TRAY_OPEN, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, labels::TRAY_QUIT, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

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

fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id: &str = event.id().as_ref();
    match MenuAction::from_id(id) {
        Some(MenuAction::Open) => window::reveal_main(app),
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
