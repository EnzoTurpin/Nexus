//! Événements de souris et de clavier. Chaque envoi enfonce et relâche dans le même appel : rien ne reste
//! enfoncé si la tâche s'arrête.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE,
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LBUTTON, VK_LEFT, VK_LWIN,
    VK_MENU, VK_NEXT, VK_PRIOR, VK_RBUTTON, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE,
    VK_TAB, VK_UP, VkKeyScanExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowThreadProcessId, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WHEEL_DELTA,
};

use super::watch::OWN_EVENT;
use super::{ControlError, ScreenPoint};

/// Largeur du bureau entier dans les coordonnées absolues de Windows.
const ABSOLUTE_SPAN: i64 = 65_536;

/// Touches et boutons qui changeraient le sens d'une action si l'utilisateur les tenait.
const HELD: [VIRTUAL_KEY; 7] = [
    VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// Touche, avec Ctrl ou Maj. Ni Alt ni la touche Windows : elles changent de fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Lettre ou chiffre, cherché sur la disposition du clavier de l'application.
    Character(char),
    Enter,
    Tab,
    Escape,
    Space,
    Backspace,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

impl Key {
    /// Code de la touche, et si elle est du pavé étendu.
    fn code(self, window: HWND) -> Result<(VIRTUAL_KEY, bool), ControlError> {
        Ok(match self {
            Self::Character(character) => (scanned(character, window)?, false),
            Self::Enter => (VK_RETURN, false),
            Self::Tab => (VK_TAB, false),
            Self::Escape => (VK_ESCAPE, false),
            Self::Space => (VK_SPACE, false),
            Self::Backspace => (VK_BACK, false),
            Self::Delete => (VK_DELETE, true),
            Self::Home => (VK_HOME, true),
            Self::End => (VK_END, true),
            Self::PageUp => (VK_PRIOR, true),
            Self::PageDown => (VK_NEXT, true),
            Self::Left => (VK_LEFT, true),
            Self::Right => (VK_RIGHT, true),
            Self::Up => (VK_UP, true),
            Self::Down => (VK_DOWN, true),
        })
    }
}

/// Touche qui donne `character` sans autre touche, sur la disposition de `window`.
fn scanned(character: char, window: HWND) -> Result<VIRTUAL_KEY, ControlError> {
    let unit = u16::try_from(u32::from(character)).map_err(|_| ControlError::Unsupported)?;
    // SAFETY: aucun pointeur vers notre mémoire ; une fenêtre disparue rend le fil 0, le nôtre.
    let scanned = unsafe {
        VkKeyScanExW(
            unit,
            GetKeyboardLayout(GetWindowThreadProcessId(window, None)),
        )
    };
    // Octet haut : touches à tenir en plus, ou -1 si le caractère n'existe pas.
    let [code, held] = scanned.to_le_bytes();
    if held == 0 {
        Ok(VIRTUAL_KEY(u16::from(code)))
    } else {
        Err(ControlError::Unsupported)
    }
}

/// Vrai si l'utilisateur tient une touche ou un bouton.
pub(super) fn is_anything_held() -> bool {
    HELD.iter()
        // SAFETY: aucun pointeur. Le signe du résultat dit si la touche est enfoncée.
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

pub(super) fn move_to(point: ScreenPoint) -> Result<(), ControlError> {
    // SAFETY: aucun pointeur.
    let [left, top, width, height] = [
        SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
        SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN,
    ]
    .map(|metric| unsafe { GetSystemMetrics(metric) });
    let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let x = absolute(point.x, left, width)?;
    let y = absolute(point.y, top, height)?;
    send(&[mouse(x, y, 0, flags)])
}

/// Coordonnée absolue du milieu du pixel `at`, sur un bureau qui commence à `start` et mesure `length`.
fn absolute(at: i32, start: i32, length: i32) -> Result<i32, ControlError> {
    let inside = i64::from(at) - i64::from(start);
    let length = i64::from(length);
    if inside < 0 || inside >= length {
        return Err(ControlError::Elsewhere);
    }
    i32::try_from((inside * ABSOLUTE_SPAN + ABSOLUTE_SPAN / 2) / length)
        .map_err(|_| ControlError::Elsewhere)
}

pub(super) fn click(button: Button, times: usize) -> Result<(), ControlError> {
    let (down, up) = match button {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
    };
    send(&[mouse(0, 0, 0, down), mouse(0, 0, 0, up)].repeat(times))
}

/// Tourne la molette de `right` et `down` crans.
pub(super) fn scroll(right: i32, down: i32) -> Result<(), ControlError> {
    let step = WHEEL_DELTA.cast_signed();
    let turns = [(-down, MOUSEEVENTF_WHEEL), (right, MOUSEEVENTF_HWHEEL)];
    let events: Vec<INPUT> = turns
        .into_iter()
        .filter(|(notches, _)| *notches != 0)
        .map(|(notches, flags)| mouse(0, 0, notches.saturating_mul(step), flags))
        .collect();
    send(&events)
}

pub(super) fn press(stroke: Stroke, window: HWND) -> Result<(), ControlError> {
    // Avec Ctrl ou Maj, Échap ouvre le menu Démarrer ou un gestionnaire de tâches ; Ctrl+Tab change d'onglet.
    let leaves = match stroke.key {
        Key::Escape => stroke.ctrl || stroke.shift,
        Key::Tab => stroke.ctrl,
        _ => false,
    };
    if leaves {
        return Err(ControlError::Unsupported);
    }
    let (code, is_extended) = stroke.key.code(window)?;
    let extended = if is_extended {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    let held = [(stroke.ctrl, VK_CONTROL), (stroke.shift, VK_SHIFT)];
    let held = || held.into_iter().filter(|(is_held, _)| *is_held);
    let none = KEYBD_EVENT_FLAGS(0);
    let mut events: Vec<INPUT> = held().map(|(_, key)| keyboard(key, 0, none)).collect();
    events.push(keyboard(code, 0, extended));
    events.push(keyboard(code, 0, extended | KEYEVENTF_KEYUP));
    events.extend(held().map(|(_, key)| keyboard(key, 0, KEYEVENTF_KEYUP)));
    send(&events)
}

/// Écrit `text` ; un retour à la ligne est la touche Entrée.
pub(super) fn write(text: &str) -> Result<(), ControlError> {
    let mut units = [0_u16; 2];
    let mut events = Vec::new();
    for character in text.chars() {
        if character == '\n' {
            events.push(keyboard(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)));
            events.push(keyboard(VK_RETURN, 0, KEYEVENTF_KEYUP));
            continue;
        }
        for unit in character.encode_utf16(&mut units) {
            let none = VIRTUAL_KEY(0);
            events.push(keyboard(none, *unit, KEYEVENTF_UNICODE));
            events.push(keyboard(none, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    send(&events)
}

fn send(events: &[INPUT]) -> Result<(), ControlError> {
    if inserted(events) == events.len() {
        return Ok(());
    }
    // Une partie seulement est passée : tout ce qui a pu être enfoncé est relâché.
    let releases: Vec<INPUT> = events
        .iter()
        .filter(|event| is_release(event))
        .copied()
        .collect();
    if inserted(&releases) != releases.len() {
        tracing::warn!("touches peut-être restées enfoncées");
    }
    Err(ControlError::Blocked)
}

/// Nombre d'événements acceptés par Windows.
fn inserted(events: &[INPUT]) -> usize {
    let Ok(size) = i32::try_from(size_of::<INPUT>()) else {
        return 0;
    };
    // SAFETY: les événements vivent pendant l'appel, et `size` est la taille de l'un d'eux.
    let count = unsafe { SendInput(events, size) };
    usize::try_from(count).unwrap_or(0)
}

fn is_release(event: &INPUT) -> bool {
    if event.r#type == INPUT_KEYBOARD {
        // SAFETY: `keyboard` a rempli ce champ de l'union pour ce type.
        unsafe { event.Anonymous.ki }
            .dwFlags
            .contains(KEYEVENTF_KEYUP)
    } else {
        // SAFETY: `mouse` a rempli ce champ de l'union pour ce type.
        let flags = unsafe { event.Anonymous.mi }.dwFlags;
        flags == MOUSEEVENTF_LEFTUP || flags == MOUSEEVENTF_RIGHTUP
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data.cast_unsigned(),
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_EVENT,
            },
        },
    }
}

fn keyboard(key: VIRTUAL_KEY, unit: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unit,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_EVENT,
            },
        },
    }
}

/// Déplace la souris sans notre marque, comme le ferait l'utilisateur.
#[cfg(test)]
pub(super) fn move_like_someone_else(distance: i32) -> Result<(), ControlError> {
    let mut event = mouse(distance, distance, 0, MOUSEEVENTF_MOVE);
    event.Anonymous.mi.dwExtraInfo = 0;
    send(&[event])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reach_every_pixel_when_desktop_spans_two_screens() {
        // Arrange : un écran à gauche du principal.
        let (start, length) = (-1_920, 3_840);

        // Act
        let missed = (start..start + length).find(|at| {
            let absolute = absolute(*at, start, length).expect("pixel du bureau");
            i64::from(absolute) * i64::from(length) / ABSOLUTE_SPAN + i64::from(start)
                != i64::from(*at)
        });

        // Assert
        assert_eq!(missed, None);
    }

    #[test]
    fn should_refuse_point_when_outside_the_desktop() {
        // Act
        let outside = absolute(1_920, 0, 1_920);

        // Assert
        assert_eq!(outside, Err(ControlError::Elsewhere));
    }

    #[test]
    fn should_release_keys_when_only_part_was_accepted() {
        // Arrange
        let down = keyboard(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0));
        let up = keyboard(VK_CONTROL, 0, KEYEVENTF_KEYUP);

        // Act
        let releases = [down, up].map(|event| is_release(&event));

        // Assert
        assert_eq!(releases, [false, true]);
    }
}
