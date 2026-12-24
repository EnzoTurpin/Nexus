//! Actions dans la fenêtre d'une tâche. Bloquantes, quelques dixièmes de seconde.

use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::element::{Element, ElementKind, element_at, focused_element};
use super::input::{self, Button, Stroke};
use super::target::ControlledWindow;
use super::watch::UserWatch;
use super::{ControlError, ScreenPoint};

/// Temps laissé à l'application pour réagir au passage de la souris.
const HOVER: Duration = Duration::from_millis(80);

/// Caractères écrits entre deux vérifications.
const CHUNK: usize = 16;

/// Temps laissé à l'application pour écrire un morceau.
const CHUNK_PAUSE: Duration = Duration::from_millis(15);

/// Temps laissé à l'application pour déplacer le clavier après un retour à la ligne.
const LINE_PAUSE: Duration = Duration::from_millis(100);

/// Clics d'affilée au plus : trois sélectionnent un paragraphe.
const MAX_CLICKS: usize = 3;

/// Crans de molette au plus en une fois.
const MAX_NOTCHES: i32 = 20;

impl ControlledWindow {
    /// Élément à `point`, à montrer aux règles avant un clic.
    ///
    /// # Errors
    ///
    /// Point hors de la fenêtre, ou application qui ne répond pas.
    pub fn element_at(&self, point: ScreenPoint) -> Result<Element, ControlError> {
        self.holds(point)?;
        element_at(point, self.is_browser()?)
    }

    /// Élément qui reçoit le clavier, à montrer aux règles avant une frappe.
    ///
    /// # Errors
    ///
    /// Fenêtre plus devant, ou application qui ne répond pas.
    pub fn focused(&self, watch: &UserWatch) -> Result<Element, ControlError> {
        self.ready(watch)?;
        focused_element(self.is_browser()?)
    }

    /// Clique `times` fois à `point`, si `expected` y est toujours.
    ///
    /// # Errors
    ///
    /// [`ControlError`] : la souris a pu être déplacée, mais rien n'a été cliqué.
    pub fn click(
        &self,
        point: ScreenPoint,
        button: Button,
        times: usize,
        expected: &Element,
        watch: &UserWatch,
    ) -> Result<(), ControlError> {
        if !(1..=MAX_CLICKS).contains(&times) {
            return Err(ControlError::Unsupported);
        }
        self.hover(point, watch)?;
        if !element_at(point, false)?.is_unchanged(expected) {
            return Err(ControlError::Changed);
        }
        // Lire l'élément a pris du temps : tout est revérifié au dernier moment.
        self.still_at(point, watch)?;
        input::click(button, times)
    }

    /// Tourne la molette au-dessus de `point`, vers la droite et vers le bas. Un élément dont elle change la
    /// valeur doit être celui que l'on attend, `expected`.
    ///
    /// # Errors
    ///
    /// [`ControlError`] : la souris a pu être déplacée.
    pub fn scroll(
        &self,
        point: ScreenPoint,
        right: i32,
        down: i32,
        expected: &Element,
        watch: &UserWatch,
    ) -> Result<(), ControlError> {
        self.hover(point, watch)?;
        // Ailleurs, ce qui défile change sans cesse et ne se compare pas.
        let found = element_at(point, false)?;
        if found.is_adjustable && !found.is_unchanged(expected) {
            return Err(ControlError::Changed);
        }
        self.still_at(point, watch)?;
        let bounded = |notches: i32| notches.clamp(-MAX_NOTCHES, MAX_NOTCHES);
        input::scroll(bounded(right), bounded(down))
    }

    /// Appuie sur `stroke`, si `expected` a toujours le clavier.
    ///
    /// # Errors
    ///
    /// [`ControlError`], sans rien taper.
    pub fn press(
        &self,
        stroke: Stroke,
        expected: &Element,
        watch: &UserWatch,
    ) -> Result<(), ControlError> {
        self.still_in(expected, watch)?;
        input::press(stroke, self.handle())
    }

    /// Écrit `text` dans `expected`, par morceaux : s'arrête dès que quelque chose change. Un retour à la
    /// ligne n'est accepté que dans un champ à plusieurs lignes : ailleurs, il valide ou change de champ.
    ///
    /// # Errors
    ///
    /// [`ControlError`] : le début du texte a pu être écrit.
    pub fn write(
        &self,
        text: &str,
        expected: &Element,
        watch: &UserWatch,
    ) -> Result<(), ControlError> {
        let text = text.replace("\r\n", "\n");
        if text.chars().any(|c| c.is_control() && c != '\n') {
            return Err(ControlError::Unsupported);
        }
        if text.contains('\n') && expected.kind != (ElementKind::Text { multiline: true }) {
            return Err(ControlError::Unsupported);
        }
        for piece in pieces(&text) {
            self.still_in(expected, watch)?;
            input::write(&piece)?;
            std::thread::sleep(if piece == "\n" {
                LINE_PAUSE
            } else {
                CHUNK_PAUSE
            });
        }
        Ok(())
    }

    fn hover(&self, point: ScreenPoint, watch: &UserWatch) -> Result<(), ControlError> {
        self.rested(watch)?;
        self.holds(point)?;
        input::move_to(point)?;
        std::thread::sleep(HOVER);
        Ok(())
    }

    /// Rien n'a changé depuis que la souris est arrivée à `point`.
    fn still_at(&self, point: ScreenPoint, watch: &UserWatch) -> Result<(), ControlError> {
        self.rested(watch)?;
        self.holds(point)?;
        if cursor()? == point {
            Ok(())
        } else {
            Err(ControlError::UserActive)
        }
    }

    /// Le clavier va toujours à `expected`, qui n'est pas un mot de passe.
    fn still_in(&self, expected: &Element, watch: &UserWatch) -> Result<(), ControlError> {
        self.ready(watch)?;
        let focused = focused_element(false)?;
        if focused.is_password {
            return Err(ControlError::Password);
        }
        // Le contenu d'un champ change à la frappe ; un bouton doit toujours dire la même chose.
        let is_expected = if matches!(expected.kind, ElementKind::Text { .. }) {
            focused.is_same_field(expected)
        } else {
            focused.is_unchanged(expected)
        };
        if !is_expected {
            return Err(ControlError::Changed);
        }
        self.rested(watch)
    }

    fn rested(&self, watch: &UserWatch) -> Result<(), ControlError> {
        self.ready(watch)?;
        if input::is_anything_held() {
            return Err(ControlError::UserActive);
        }
        Ok(())
    }
}

/// Morceaux écrits entre deux vérifications. Un retour à la ligne est seul dans le sien : il peut déplacer
/// le clavier, et rien ne doit le suivre sans vérification.
fn pieces(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for line in text.split_inclusive('\n') {
        let written: Vec<char> = line.trim_end_matches('\n').chars().collect();
        pieces.extend(written.chunks(CHUNK).map(|chunk| chunk.iter().collect()));
        if line.ends_with('\n') {
            pieces.push("\n".to_owned());
        }
    }
    pieces
}

fn cursor() -> Result<ScreenPoint, ControlError> {
    let mut at = POINT::default();
    // SAFETY: `at` est une variable locale vivante pendant l'appel.
    unsafe { GetCursorPos(&raw mut at) }?;
    Ok(ScreenPoint { x: at.x, y: at.y })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_isolate_line_breaks_when_cutting_text() {
        // Act
        let cut = pieces("jean\n\nsecret");

        // Assert
        assert_eq!(cut, ["jean", "\n", "\n", "secret"]);
    }

    #[test]
    fn should_cut_long_line_when_it_exceeds_one_piece() {
        // Act
        let cut = pieces("0123456789abcdefgh");

        // Assert
        assert_eq!(cut, ["0123456789abcdef", "gh"]);
    }
}
