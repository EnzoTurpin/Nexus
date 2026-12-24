//! Gestes demandés par Claude avec l'outil `computer_toolset_20260801`. Son entrée n'est pas garantie par
//! l'API : elle est relue ici, et tout ce que NEXUS ne sait pas faire est refusé.

use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaComputerCursorPositionConfig, BetaComputerHoldKeyConfig, BetaComputerLeftClickDragConfig,
    BetaComputerLeftMouseDownConfig, BetaComputerLeftMouseUpConfig, BetaComputerMiddleClickConfig,
    BetaComputerMouseMoveConfig, BetaComputerToolset20260801, BetaComputerToolsetConfigs,
    BetaToolUseBlock,
};
use serde::Deserialize;

use super::pilot::{MouseButton, PictureArea, PicturePoint, WindowAct};
use super::{ControlKey, KeyPress};

/// Nom de la famille d'outils dans les appels de Claude.
const TOOLSET: &str = "computer";
/// Longueur maximale d'un texte écrit en une fois : l'utilisateur doit pouvoir l'arrêter vite.
const MAX_TEXT_CHARS: usize = 1_000;
const MAX_REPEAT: usize = 20;
const MAX_NOTCHES: i32 = 20;
const MAX_WAIT: Duration = Duration::from_secs(5);

const INVALID: &str = "Entrée invalide pour cette action.";
const UNKNOWN: &str = "NEXUS ne propose pas cette action.";
const NO_POINT: &str = "Donne les coordonnées du point visé, dans la dernière image de la fenêtre.";
const NO_MODIFIER: &str = "NEXUS ne tient pas de touche pendant un clic ou un défilement.";
const UNKNOWN_KEY: &str = "NEXUS n'appuie pas sur cette touche. Il connaît les flèches, Return, Tab, \
     Escape, BackSpace, Delete, Home, End, Page_Up, Page_Down, space, et ctrl avec a, f, z, y, b, i, u ou s.";
const TOO_MANY: &str = "20 répétitions au plus.";
const CONTROL_CHARACTER: &str =
    "Tabulation ou caractère invisible : écris sans, ou appuie sur Tab.";
const TOO_LONG: &str =
    "1 000 caractères au plus en une fois : écris la suite dans une autre action.";

/// Geste compris.
pub(super) enum Gesture {
    Look,
    Zoom(PictureArea),
    Wait(Duration),
    Act { act: WindowAct, repeat: usize },
}

/// Famille d'outils proposée à Claude, sans les gestes que NEXUS ne fait pas.
pub(super) fn toolset() -> BetaComputerToolset20260801 {
    let configs = BetaComputerToolsetConfigs::new()
        .cursor_position(BetaComputerCursorPositionConfig::new().enabled(false))
        .hold_key(BetaComputerHoldKeyConfig::new().enabled(false))
        .left_click_drag(BetaComputerLeftClickDragConfig::new().enabled(false))
        .left_mouse_down(BetaComputerLeftMouseDownConfig::new().enabled(false))
        .left_mouse_up(BetaComputerLeftMouseUpConfig::new().enabled(false))
        .middle_click(BetaComputerMiddleClickConfig::new().enabled(false))
        .mouse_move(BetaComputerMouseMoveConfig::new().enabled(false));
    BetaComputerToolset20260801::new().configs(configs)
}

#[derive(Deserialize)]
struct ClickInput {
    coordinate: Option<[u32; 2]>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ScrollInput {
    scroll_direction: String,
    scroll_amount: i32,
    coordinate: Option<[u32; 2]>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ZoomInput {
    region: [u32; 4],
}

#[derive(Deserialize)]
struct TypeInput {
    text: String,
}

#[derive(Deserialize)]
struct KeyInput {
    text: String,
    repeat: Option<usize>,
}

#[derive(Deserialize)]
struct WaitInput {
    duration: u64,
}

/// Comprend l'appel `call`, ou dit à Claude pourquoi il est refusé.
pub(super) fn read(call: &BetaToolUseBlock) -> Result<Gesture, &'static str> {
    if call.toolset_name.as_deref() != Some(TOOLSET) {
        return Err(UNKNOWN);
    }
    match call.name.as_str() {
        "screenshot" => Ok(Gesture::Look),
        "zoom" => {
            let ZoomInput {
                region: [left, top, right, bottom],
            } = input(call)?;
            Ok(Gesture::Zoom(PictureArea {
                from: PicturePoint { x: left, y: top },
                to: PicturePoint {
                    x: right,
                    y: bottom,
                },
            }))
        }
        "wait" => {
            let wait: WaitInput = input(call)?;
            Ok(Gesture::Wait(
                Duration::from_secs(wait.duration).min(MAX_WAIT),
            ))
        }
        "left_click" => click(call, MouseButton::Left, 1),
        "double_click" => click(call, MouseButton::Left, 2),
        "triple_click" => click(call, MouseButton::Left, 3),
        "right_click" => click(call, MouseButton::Right, 1),
        "scroll" => scroll(call),
        "type" => {
            let TypeInput { text } = input(call)?;
            if text.chars().count() > MAX_TEXT_CHARS {
                return Err(TOO_LONG);
            }
            if text
                .chars()
                .any(|letter| letter.is_control() && !matches!(letter, '\n' | '\r'))
            {
                return Err(CONTROL_CHARACTER);
            }
            Ok(once(WindowAct::Write(text)))
        }
        "key" => press(call),
        _ => Err(UNKNOWN),
    }
}

fn input<'a, T: Deserialize<'a>>(call: &'a BetaToolUseBlock) -> Result<T, &'static str> {
    T::deserialize(&call.input).map_err(|_| INVALID)
}

const fn once(act: WindowAct) -> Gesture {
    Gesture::Act { act, repeat: 1 }
}

fn click(
    call: &BetaToolUseBlock,
    button: MouseButton,
    times: usize,
) -> Result<Gesture, &'static str> {
    let ClickInput { coordinate, text } = input(call)?;
    Ok(once(WindowAct::Click {
        at: point(coordinate, text.as_deref())?,
        button,
        times,
    }))
}

fn point(coordinate: Option<[u32; 2]>, held: Option<&str>) -> Result<PicturePoint, &'static str> {
    if held.is_some_and(|held| !held.is_empty()) {
        return Err(NO_MODIFIER);
    }
    let [x, y] = coordinate.ok_or(NO_POINT)?;
    Ok(PicturePoint { x, y })
}

fn scroll(call: &BetaToolUseBlock) -> Result<Gesture, &'static str> {
    let ScrollInput {
        scroll_direction,
        scroll_amount,
        coordinate,
        text,
    } = input(call)?;
    let at = point(coordinate, text.as_deref())?;
    let notches = scroll_amount.clamp(0, MAX_NOTCHES);
    let (right, down) = match scroll_direction.as_str() {
        "up" => (0, -notches),
        "down" => (0, notches),
        "left" => (-notches, 0),
        "right" => (notches, 0),
        _ => return Err(INVALID),
    };
    Ok(once(WindowAct::Scroll { at, right, down }))
}

fn press(call: &BetaToolUseBlock) -> Result<Gesture, &'static str> {
    let KeyInput { text, repeat } = input(call)?;
    let repeat = repeat.unwrap_or(1);
    if !(1..=MAX_REPEAT).contains(&repeat) {
        return Err(TOO_MANY);
    }
    let press = combination(&text).ok_or(UNKNOWN_KEY)?;
    Ok(Gesture::Act {
        act: WindowAct::Press(press),
        repeat,
    })
}

/// Touche d'une combinaison comme « ctrl+a » ; rien si NEXUS ne la connaît pas.
fn combination(text: &str) -> Option<KeyPress> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = named_key(parts.pop()?)?;
    let mut press = KeyPress {
        key,
        ctrl: false,
        shift: false,
    };
    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => press.ctrl = true,
            "shift" => press.shift = true,
            _ => return None,
        }
    }
    Some(press)
}

fn named_key(name: &str) -> Option<ControlKey> {
    let mut letters = name.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        // « ctrl+A » : la majuscule demanderait Maj en plus.
        return Some(ControlKey::Character(letter.to_ascii_lowercase()));
    }
    Some(match name.to_ascii_lowercase().as_str() {
        "return" | "enter" | "kp_enter" => ControlKey::Enter,
        "tab" => ControlKey::Tab,
        "escape" | "esc" => ControlKey::Escape,
        "space" => ControlKey::Space,
        "backspace" => ControlKey::Backspace,
        "delete" | "del" => ControlKey::Delete,
        "home" => ControlKey::Home,
        "end" => ControlKey::End,
        "page_up" | "pageup" | "prior" => ControlKey::PageUp,
        "page_down" | "pagedown" | "next" => ControlKey::PageDown,
        "left" => ControlKey::Left,
        "right" => ControlKey::Right,
        "up" => ControlKey::Up,
        "down" => ControlKey::Down,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn call(name: &str, input: &Value) -> BetaToolUseBlock {
        serde_json::from_value(json!({
            "type": "tool_use", "id": "toolu_1", "name": name, "toolset_name": "computer",
            "input": input
        }))
        .expect("appel valide")
    }

    fn act(name: &str, input: &Value) -> Option<(WindowAct, usize)> {
        match read(&call(name, input)) {
            Ok(Gesture::Act { act, repeat }) => Some((act, repeat)),
            _ => None,
        }
    }

    fn refusal(name: &str, input: &Value) -> Option<&'static str> {
        read(&call(name, input)).err()
    }

    #[test]
    fn should_click_twice_when_double_click_is_asked() {
        // Act
        let read = act("double_click", &json!({ "coordinate": [12, 34] }));

        // Assert
        let expected = WindowAct::Click {
            at: PicturePoint { x: 12, y: 34 },
            button: MouseButton::Left,
            times: 2,
        };
        assert!(read == Some((expected, 1)));
    }

    #[test]
    fn should_refuse_click_when_point_is_missing_or_negative() {
        // Act
        let refusals = [json!({}), json!({ "coordinate": [-3, 4] })]
            .map(|input| refusal("left_click", &input));

        // Assert
        assert_eq!(refusals, [Some(NO_POINT), Some(INVALID)]);
    }

    #[test]
    fn should_refuse_click_when_a_key_is_held() {
        // Arrange
        let input = json!({ "coordinate": [1, 1], "text": "ctrl" });

        // Act
        let refused = refusal("left_click", &input);

        // Assert
        assert_eq!(refused, Some(NO_MODIFIER));
    }

    #[test]
    fn should_bound_scroll_when_amount_is_huge() {
        // Arrange
        let input = json!({
            "coordinate": [1, 2], "scroll_direction": "up", "scroll_amount": 900
        });

        // Act
        let read = act("scroll", &input);

        // Assert
        let expected = WindowAct::Scroll {
            at: PicturePoint { x: 1, y: 2 },
            right: 0,
            down: -20,
        };
        assert!(read == Some((expected, 1)));
    }

    #[test]
    fn should_read_shortcut_when_keys_are_combined() {
        // Act
        let read = act("key", &json!({ "text": "ctrl+shift+Return", "repeat": 3 }));

        // Assert
        let expected = KeyPress {
            key: ControlKey::Enter,
            ctrl: true,
            shift: true,
        };
        assert!(read == Some((WindowAct::Press(expected), 3)));
    }

    #[test]
    fn should_refuse_key_when_it_changes_window() {
        // Act
        let refusals = ["alt+Tab", "super", "super+r", "F4"]
            .map(|key| refusal("key", &json!({ "text": key })));

        // Assert
        assert_eq!(refusals, [Some(UNKNOWN_KEY); 4]);
    }

    #[test]
    fn should_refuse_key_when_repeated_too_often() {
        // Act
        let refusals =
            [0, 21].map(|repeat| refusal("key", &json!({ "text": "Down", "repeat": repeat })));

        // Assert
        assert_eq!(refusals, [Some(TOO_MANY); 2]);
    }

    #[test]
    fn should_refuse_text_when_too_long_to_stop() {
        // Act
        let refused = refusal("type", &json!({ "text": "a".repeat(1_001) }));

        // Assert
        assert_eq!(refused, Some(TOO_LONG));
    }

    #[test]
    fn should_refuse_text_when_it_holds_a_tab() {
        assert_eq!(
            refusal("type", &json!({ "text": "a\tb" })),
            Some(CONTROL_CHARACTER)
        );
    }

    #[test]
    fn should_shorten_wait_when_claude_asks_minutes() {
        // Act
        let read = read(&call("wait", &json!({ "duration": 300 })));

        // Assert
        assert!(matches!(read, Ok(Gesture::Wait(wait)) if wait == MAX_WAIT));
    }

    #[test]
    fn should_refuse_when_gesture_is_unknown_or_from_another_toolset() {
        // Arrange
        let mut foreign = call("left_click", &json!({ "coordinate": [1, 1] }));
        foreign.toolset_name = None;

        // Act
        let refusals = [refusal("left_click_drag", &json!({})), read(&foreign).err()];

        // Assert
        assert_eq!(refusals, [Some(UNKNOWN); 2]);
    }

    #[test]
    fn should_withhold_gestures_when_nexus_cannot_do_them() {
        // Act
        let sent = serde_json::to_value(toolset()).expect("outil sérialisé");

        // Assert
        let withheld: Vec<&String> = sent["configs"]
            .as_object()
            .expect("réglages")
            .keys()
            .collect();
        assert_eq!(
            withheld,
            [
                "cursor_position",
                "hold_key",
                "left_click_drag",
                "left_mouse_down",
                "left_mouse_up",
                "middle_click",
                "mouse_move"
            ]
        );
    }
}
