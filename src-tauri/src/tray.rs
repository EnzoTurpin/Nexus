//! Icône de la zone de notification et son menu : ouvrir NEXUS, couper le micro de l'appel
//! « Nexus », arrêt d'urgence, quitter.

use std::sync::atomic::{AtomicBool, Ordering};

use nexus_session::ipc::WakeStateDto;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::{emergency, labels, waking, window};

const TRAY_ID: &str = "nexus";
const MENU_OPEN: &str = "open";
const MENU_STOP: &str = "emergency-stop";
const MENU_WAKING: &str = "waking";
const MENU_QUIT: &str = "quit";

/// Action associée à un élément du menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Open,
    EmergencyStop,
    ToggleWaking,
    Quit,
}

impl MenuAction {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            MENU_OPEN => Some(Self::Open),
            MENU_STOP => Some(Self::EmergencyStop),
            MENU_WAKING => Some(Self::ToggleWaking),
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
    // Grisé tant qu'aucun profil ouvert n'utilise l'appel « Nexus ».
    let waking = MenuItem::with_id(
        app,
        MENU_WAKING,
        labels::TRAY_PAUSE_WAKING,
        false,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, labels::TRAY_QUIT, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &waking, &stop, &quit])?;
    app.manage(StopItem(stop));
    app.manage(WakingItem {
        item: waking,
        paused: AtomicBool::new(false),
    });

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

/// Élément du menu qui coupe ou rouvre le micro de l'appel « Nexus ».
struct WakingItem<R: Runtime> {
    item: MenuItem<R>,
    /// Le micro est coupé : l'élément le rouvre.
    paused: AtomicBool,
}

/// Montre sur l'icône si le micro est ouvert en attente de « Nexus », et règle le menu. `state` :
/// rien si le profil n'utilise pas l'appel.
///
/// # Errors
///
/// Le point du micro ne peut pas être montré.
pub fn show_waking<R: Runtime>(
    app: &AppHandle<R>,
    state: Option<WakeStateDto>,
) -> tauri::Result<()> {
    show_waking_item(app, state);
    show_microphone(app, is_open(state))
}

/// Vrai si le micro est ouvert en attente de « Nexus ».
pub fn is_open(state: Option<WakeStateDto>) -> bool {
    matches!(
        state,
        Some(WakeStateDto::Listening | WakeStateDto::Attentive)
    )
}

fn show_waking_item<R: Runtime>(app: &AppHandle<R>, state: Option<WakeStateDto>) {
    let paused = state == Some(WakeStateDto::Paused);
    let Some(waking) = app.try_state::<WakingItem<R>>() else {
        tracing::warn!("menu de l'icône absent : appel « Nexus » non montré");
        return;
    };
    waking.paused.store(paused, Ordering::Release);
    let label = if paused {
        labels::TRAY_RESUME_WAKING
    } else {
        labels::TRAY_PAUSE_WAKING
    };
    let changed = waking
        .item
        .set_text(label)
        .and_then(|()| waking.item.set_enabled(state.is_some()));
    if let Err(error) = changed {
        tracing::warn!(%error, "menu de l'appel « Nexus » non mis à jour");
    }
}

fn show_microphone<R: Runtime>(app: &AppHandle<R>, open: bool) -> tauri::Result<()> {
    let (Some(tray), Some(icon)) = (app.tray_by_id(TRAY_ID), app.default_window_icon()) else {
        return Err(tauri::Error::WindowNotFound);
    };
    let (width, height) = (icon.width(), icon.height());
    let (icon, tooltip) = if open {
        let marked = with_dot(icon.rgba(), width);
        (
            Image::new_owned(marked, width, height),
            labels::TRAY_TOOLTIP_LISTENING,
        )
    } else {
        (icon.clone().to_owned(), labels::TRAY_TOOLTIP)
    };
    tray.set_icon(Some(icon))?;
    tray.set_tooltip(Some(tooltip))
}

/// Ambre des alertes de l'interface, opaque.
const DOT: [u8; 4] = [0xff, 0xb5, 0x47, 0xff];

/// Image `rgba` avec un point ambre dans son quart en bas à droite, comme le témoin du micro.
fn with_dot(rgba: &[u8], width: u32) -> Vec<u8> {
    let mut marked = rgba.to_vec();
    let width = usize::try_from(width).unwrap_or(usize::MAX).max(1);
    let radius = width / 4;
    let center = width.saturating_sub(radius + 1);
    for (rank, pixel) in marked.as_chunks_mut().0.iter_mut().enumerate() {
        let across = (rank % width).abs_diff(center);
        let down = (rank / width).abs_diff(center);
        if across * across + down * down <= radius * radius {
            *pixel = DOT;
        }
    }
    marked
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
        Some(MenuAction::ToggleWaking) => {
            let paused = app
                .try_state::<WakingItem<R>>()
                .is_some_and(|waking| waking.paused.load(Ordering::Acquire));
            waking::toggle(app, !paused);
        }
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
    fn should_return_toggle_when_the_id_is_the_waking_item() {
        // Act
        let action = MenuAction::from_id(MENU_WAKING);

        // Assert
        assert_eq!(action, Some(MenuAction::ToggleWaking));
    }

    #[test]
    fn should_mark_only_bottom_right_corner_when_microphone_open() {
        // Arrange
        let icon = vec![0; 8 * 8 * 4];

        // Act
        let marked = with_dot(&icon, 8);

        // Assert
        let pixel = |x: usize, y: usize| marked[(y * 8 + x) * 4..][..4].to_vec();
        assert_eq!(pixel(5, 5), DOT);
        assert_eq!([pixel(0, 0), pixel(7, 0), pixel(0, 7)], [[0; 4]; 3]);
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
