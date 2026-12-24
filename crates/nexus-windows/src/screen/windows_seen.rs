//! Fenêtres visibles : celle où l'utilisateur travaille, et celles de NEXUS, à écarter de l'image.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WINDOW_EX_STYLE, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows_core::BOOL;

use super::ScreenError;

/// Bureau et barres des tâches.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

/// Fenêtre visible, telle que le choix de l'écran la voit.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    window: HWND,
    /// Fenêtre de ce programme.
    is_own: bool,
    /// Le clavier va à cette fenêtre.
    is_foreground: bool,
    /// Toujours devant les autres, même quand l'utilisateur n'y travaille pas.
    is_topmost: bool,
    role: Role,
}

impl Seen {
    pub(super) const fn window(&self) -> HWND {
        self.window
    }

    pub(super) const fn is_own(&self) -> bool {
        self.is_own
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Fenêtre d'application.
    Application,
    /// Boîte sans titre ou surcouche : ne compte que si le clavier y va.
    Accessory,
    /// Bureau, barre des tâches, ou fenêtre que Windows garde cachée.
    System,
}

/// Fenêtre où l'utilisateur travaille : celle du premier plan ou, si c'est NEXUS ou le bureau, la
/// première derrière, de l'avant vers l'arrière. Une fenêtre toujours devant ne vaut qu'à défaut d'autre.
pub(crate) fn chosen(windows: &[Seen]) -> Option<HWND> {
    let of_user = || windows.iter().filter(|seen| !seen.is_own);
    let applications = || of_user().filter(|seen| seen.role == Role::Application);
    of_user()
        .find(|seen| seen.is_foreground && seen.role != Role::System)
        .or_else(|| applications().find(|seen| !seen.is_topmost))
        .or_else(|| applications().next())
        .map(|seen| seen.window)
}

/// Fenêtres d'application des autres programmes, de l'avant vers l'arrière.
pub(crate) fn applications(windows: &[Seen]) -> impl Iterator<Item = HWND> {
    windows
        .iter()
        .filter(|seen| !seen.is_own && seen.role == Role::Application)
        .map(|seen| seen.window)
}

/// Fenêtres visibles, de l'avant vers l'arrière.
pub(crate) fn list_windows() -> Result<Vec<Seen>, ScreenError> {
    let mut found: Vec<HWND> = Vec::new();
    let target = LPARAM((&raw mut found).expose_provenance().cast_signed());
    // SAFETY: l'appel est synchrone : `found` vit pendant toute l'énumération, et `collect` est seule à
    // s'en servir.
    unsafe { EnumWindows(Some(collect), target) }?;
    // SAFETY: aucun argument ; la fenêtre peut être nulle, et n'égale alors aucune autre.
    let foreground = unsafe { GetForegroundWindow() };
    Ok(found
        .into_iter()
        .filter_map(|window| describe(window, foreground))
        .collect())
}

/// Ajoute `window` au vecteur que désigne `target`, si elle est visible.
extern "system" fn collect(window: HWND, target: LPARAM) -> BOOL {
    let target = std::ptr::with_exposed_provenance_mut::<Vec<HWND>>(target.0.cast_unsigned());
    // SAFETY: une fenêtre disparue est refusée par Windows ; aucun pointeur n'est passé.
    if unsafe { IsWindowVisible(window) }.as_bool() {
        // SAFETY: `target` vient de `list_windows`, qui attend la fin de l'énumération et n'y touche pas
        // entre-temps.
        unsafe { &mut *target }.push(window);
    }
    true.into()
}

/// Décrit `window` ; rien pour une fenêtre réduite, ou une fenêtre technique de NEXUS, jamais dessinée.
fn describe(window: HWND, foreground: HWND) -> Option<Seen> {
    // SAFETY: une fenêtre disparue est refusée par Windows ; aucun pointeur n'est passé.
    let (is_reduced, title, style) = unsafe {
        (
            IsIconic(window).as_bool(),
            GetWindowTextLengthW(window),
            GetWindowLongPtrW(window, GWL_EXSTYLE).cast_unsigned(),
        )
    };
    let has = |bits: WINDOW_EX_STYLE| usize::try_from(bits.0).is_ok_and(|bits| style & bits != 0);
    let is_own = is_own(window);
    if is_reduced || (is_own && has(WS_EX_TRANSPARENT)) {
        return None;
    }
    let role = if is_cloaked(window) || SHELL_CLASSES.contains(&class_name(window).as_str()) {
        Role::System
    } else if title == 0 || has(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) {
        Role::Accessory
    } else {
        Role::Application
    };
    Some(Seen {
        window,
        is_own,
        is_foreground: window == foreground,
        is_topmost: has(WS_EX_TOPMOST),
        role,
    })
}

fn is_own(window: HWND) -> bool {
    let mut process = 0_u32;
    // SAFETY: `process` est une variable locale, vivante pendant l'appel.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process == std::process::id()
}

/// Vrai pour une fenêtre dite visible que Windows ne montre pas, par exemple sur un autre bureau virtuel.
pub(super) fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: une fenêtre disparue est refusée par Windows. `cloaked` est une variable locale de la
    // taille annoncée, vivante pendant l'appel.
    let asked = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast::<c_void>(),
            size_of::<u32>().try_into().unwrap_or(0),
        )
    };
    asked.is_err() || cloaked != 0
}

pub(crate) fn class_name(window: HWND) -> String {
    let mut name = [0_u16; 64];
    // SAFETY: le tampon annonce sa taille et vit pendant l'appel ; un nom trop long est coupé.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let length = usize::try_from(length).unwrap_or(0);
    String::from_utf16_lossy(name.get(..length).unwrap_or_default())
}

/// Fenêtres de NEXUS écartées des captures, rendues à l'abandon.
pub(super) struct HiddenWindows(Vec<HWND>);

impl HiddenWindows {
    pub(super) fn hide(windows: &[Seen]) -> Result<Self, ScreenError> {
        let mut hidden = Self(Vec::new());
        for window in own_windows(windows) {
            // SAFETY: aucun pointeur n'est passé ; la fenêtre est à ce programme, comme l'exige l'appel.
            unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) }
                .map_err(ScreenError::OwnWindow)?;
            hidden.0.push(window);
        }
        Ok(hidden)
    }

    /// Vrai si toutes les fenêtres de NEXUS parmi `windows` sont écartées.
    pub(super) fn covers(&self, windows: &[Seen]) -> bool {
        own_windows(windows).all(|window| self.0.contains(&window))
    }
}

fn own_windows(windows: &[Seen]) -> impl Iterator<Item = HWND> {
    windows
        .iter()
        .filter(|seen| seen.is_own)
        .map(|seen| seen.window)
}

impl Drop for HiddenWindows {
    fn drop(&mut self) {
        for window in &self.0 {
            // SAFETY: comme dans `hide` ; une fenêtre fermée entre-temps est refusée par Windows.
            if let Err(error) = unsafe { SetWindowDisplayAffinity(*window, WDA_NONE) } {
                tracing::warn!(code = %error.code(), "fenêtre toujours écartée des captures");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fenêtre d'application ordinaire, désignée par `id`.
    fn application(id: usize) -> Seen {
        Seen {
            window: HWND(std::ptr::without_provenance_mut(id)),
            is_own: false,
            is_foreground: false,
            is_topmost: false,
            role: Role::Application,
        }
    }

    fn nexus_in_front(id: usize) -> Seen {
        Seen {
            is_own: true,
            is_foreground: true,
            ..application(id)
        }
    }

    #[test]
    fn should_choose_untitled_box_when_keyboard_goes_there() {
        // Arrange
        let error_box = Seen {
            is_foreground: true,
            role: Role::Accessory,
            ..application(2)
        };

        // Act
        let window = chosen(&[application(1), error_box]);

        // Assert
        assert_eq!(window, Some(error_box.window));
    }

    #[test]
    fn should_skip_window_kept_on_top_when_nexus_is_in_front() {
        // Arrange
        let video = Seen {
            is_topmost: true,
            ..application(1)
        };

        // Act
        let window = chosen(&[video, nexus_in_front(2), application(3)]);

        // Assert
        assert_eq!(window, Some(application(3).window));
    }

    #[test]
    fn should_choose_window_kept_on_top_when_it_is_alone() {
        // Arrange
        let video = Seen {
            is_topmost: true,
            ..application(1)
        };

        // Act
        let window = chosen(&[video, nexus_in_front(2)]);

        // Assert
        assert_eq!(window, Some(video.window));
    }

    #[test]
    fn should_choose_first_application_when_desktop_is_in_front() {
        // Arrange
        let desktop = Seen {
            is_foreground: true,
            role: Role::System,
            ..application(3)
        };

        // Act
        let window = chosen(&[application(1), application(2), desktop]);

        // Assert
        assert_eq!(window, Some(application(1).window));
    }

    #[test]
    fn should_choose_nothing_when_only_nexus_is_open() {
        // Act
        let window = chosen(&[nexus_in_front(1)]);

        // Assert
        assert_eq!(window, None);
    }
}
