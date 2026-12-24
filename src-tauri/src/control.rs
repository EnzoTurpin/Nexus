//! Fenêtres, souris et clavier de Windows pour une tâche (ADR-0023), appelés seulement depuis Rust.

use std::sync::{Arc, Mutex, MutexGuard};

use nexus_session::{
    AppSource, BrowserPart, CallReason, CancellationToken, ControlKey, KeyPress, MouseButton,
    PictureArea, PicturePoint, PilotError, PilotedWindow, Screenshot, Target, TargetKind,
    WindowAct, WindowDesk,
};
use nexus_windows::{
    Button, ControlError, ControlledWindow, Element, ElementKind, Key, PictureFrame, PicturePart,
    Program, ScreenImage, ScreenPoint, Stroke, UserWatch,
};
use tauri::{AppHandle, Runtime};

use crate::install;
use crate::labels::{CONTROL_HINT, CONTROL_LIMIT, CONTROL_SENSITIVE, CONTROL_TITLE};
use crate::toast::Toaster;
use crate::window::show_main_quietly;

/// Groupe et étiquette de la notification d'une tâche : il n'y en a jamais qu'une.
const TOAST: &str = "control";

/// Bureau de l'utilisateur courant.
pub struct WindowsDesk<R: Runtime> {
    app: AppHandle<R>,
    toaster: Toaster,
}

impl<R: Runtime> WindowsDesk<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        Self {
            app: app.clone(),
            toaster: Toaster::new(&app.config().identifier, install::is_installed()),
        }
    }
}

impl<R: Runtime> WindowDesk for WindowsDesk<R> {
    fn find(&self, source: &AppSource) -> Result<Arc<dyn PilotedWindow>, PilotError> {
        let window = ControlledWindow::of(|program| runs(program, source)).map_err(refused)?;
        Ok(Arc::new(TaskWindow {
            window,
            hold: Mutex::new(Hold::default()),
        }))
    }

    fn call_user(&self, reason: CallReason) {
        let line = match reason {
            CallReason::Sensitive => CONTROL_SENSITIVE,
            CallReason::Limit => CONTROL_LIMIT,
        };
        let shown = self
            .toaster
            .show([CONTROL_TITLE, line, CONTROL_HINT], TOAST, TOAST);
        if let Err(error) = shown {
            tracing::warn!(code = %error.code(), "notification de la tâche refusée");
        }
        show_main_quietly(&self.app);
    }

    fn end_call(&self) {
        if let Err(error) = self.toaster.clear_group(TOAST) {
            tracing::warn!(code = %error.code(), "notification de la tâche non effacée");
        }
    }
}

/// Vrai si `program` est celui que `source` ouvre.
fn runs(program: &Program, source: &AppSource) -> bool {
    match source {
        AppSource::Shortcut { target, .. } => program.path.to_lowercase() == target.to_lowercase(),
        AppSource::Package { family } => program
            .family
            .as_ref()
            .is_some_and(|found| found.eq_ignore_ascii_case(family)),
    }
}

/// Ce que la tâche tient en main.
#[derive(Default)]
struct Hold {
    watch: Option<UserWatch>,
    frame: Option<PictureFrame>,
    /// Action dont l'élément vient d'être montré aux règles.
    aimed: Option<(WindowAct, Element)>,
}

impl Hold {
    /// Sans surveillance, l'utilisateur a pu bouger : rien ne se fait.
    fn watch(&self) -> Result<&UserWatch, PilotError> {
        self.watch.as_ref().ok_or(PilotError::UserActive)
    }

    fn at(&self, point: PicturePoint) -> Result<ScreenPoint, PilotError> {
        self.frame
            .as_ref()
            .and_then(|frame| frame.at(point.x, point.y))
            .ok_or(PilotError::Unsupported)
    }
}

struct TaskWindow {
    window: ControlledWindow,
    hold: Mutex<Hold>,
}

impl TaskWindow {
    fn hold(&self) -> Result<MutexGuard<'_, Hold>, PilotError> {
        self.hold.lock().map_err(|_| PilotError::Unavailable)
    }

    fn described(&self, element: &Element) -> Target {
        Target {
            names: element.names.clone(),
            kind: kind(element.kind),
            is_password: element.is_password,
            is_adjustable: element.is_adjustable,
            value: element.value.clone(),
            in_browser: self.window.shows_web(),
            part: element.part.clone().map(part),
        }
    }
}

impl PilotedWindow for TaskWindow {
    fn take_over(&self, cancel: &CancellationToken) -> Result<(), PilotError> {
        let mut hold = self.hold()?;
        hold.watch = None;
        let taken = self.window.take_over(|| cancel.is_cancelled());
        hold.watch = Some(taken.map_err(refused)?);
        Ok(())
    }

    fn check(&self) -> Result<(), PilotError> {
        self.window.ready(self.hold()?.watch()?).map_err(refused)
    }

    fn pages(&self) -> Result<Option<Vec<String>>, PilotError> {
        if !self.window.is_browser().map_err(refused)? {
            return Ok(None);
        }
        self.window.pages().map(Some).map_err(refused)
    }

    fn picture(&self, fit: fn(u32, u32) -> (u32, u32)) -> Result<Screenshot, PilotError> {
        let mut hold = self.hold()?;
        let (image, frame) = self.window.picture(fit, hold.watch()?).map_err(refused)?;
        hold.frame = Some(frame);
        Ok(screenshot(image))
    }

    fn enlarged(
        &self,
        area: PictureArea,
        fit: fn(u32, u32) -> (u32, u32),
    ) -> Result<Screenshot, PilotError> {
        let hold = self.hold()?;
        let frame = hold.frame.as_ref().ok_or(PilotError::Unsupported)?;
        let part = PicturePart {
            left: area.from.x,
            top: area.from.y,
            right: area.to.x,
            bottom: area.to.y,
        };
        let enlarged = self.window.enlarged(part, frame, fit, hold.watch()?);
        enlarged.map(screenshot).map_err(refused)
    }

    fn target(&self, act: &WindowAct) -> Result<Target, PilotError> {
        let mut hold = self.hold()?;
        hold.aimed = None;
        let element = match act {
            WindowAct::Scroll { at, .. } | WindowAct::Click { at, .. } => {
                self.window.ready(hold.watch()?).map_err(refused)?;
                self.window.element_at(hold.at(*at)?)
            }
            WindowAct::Press(_) | WindowAct::Write(_) => self.window.focused(hold.watch()?),
        }
        .map_err(refused)?;
        let target = self.described(&element);
        hold.aimed = Some((act.clone(), element));
        Ok(target)
    }

    fn focused(&self) -> Result<Target, PilotError> {
        let hold = self.hold()?;
        let element = self.window.focused(hold.watch()?).map_err(refused)?;
        Ok(self.described(&element))
    }

    fn perform(&self, act: &WindowAct) -> Result<(), PilotError> {
        let mut hold = self.hold()?;
        let aimed = hold.aimed.take();
        let watch = hold.watch()?;
        // Les règles ont jugé cet élément pour cette action, et pour elle seule.
        let element = match &aimed {
            Some((judged, element)) if judged == act => element,
            _ => return Err(PilotError::Changed),
        };
        match act {
            WindowAct::Click { at, button, times } => {
                self.window
                    .click(hold.at(*at)?, side(*button), *times, element, watch)
            }
            WindowAct::Press(press) => self.window.press(stroke(*press), element, watch),
            WindowAct::Write(text) => self.window.write(text, element, watch),
            WindowAct::Scroll { at, right, down } => {
                self.window
                    .scroll(hold.at(*at)?, *right, *down, element, watch)
            }
        }
        .map_err(refused)
    }
}

fn screenshot(image: ScreenImage) -> Screenshot {
    Screenshot {
        width: image.width,
        height: image.height,
        rgb: image.rgb,
    }
}

fn part(part: nexus_windows::BrowserPart) -> BrowserPart {
    use nexus_windows::BrowserPart as Part;
    match part {
        Part::Page(pages) => BrowserPart::Page(pages),
        Part::AddressBar => BrowserPart::AddressBar,
        Part::Navigation => BrowserPart::Navigation,
        Part::Other => BrowserPart::Other,
    }
}

const fn kind(kind: ElementKind) -> TargetKind {
    match kind {
        ElementKind::Text { multiline } => TargetKind::Text { multiline },
        ElementKind::Control => TargetKind::Control,
        ElementKind::Link => TargetKind::Link,
        ElementKind::Item => TargetKind::Item,
        ElementKind::Unknown => TargetKind::Unknown,
    }
}

const fn side(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
    }
}

const fn stroke(press: KeyPress) -> Stroke {
    let key = match press.key {
        ControlKey::Character(character) => Key::Character(character),
        ControlKey::Enter => Key::Enter,
        ControlKey::Tab => Key::Tab,
        ControlKey::Escape => Key::Escape,
        ControlKey::Space => Key::Space,
        ControlKey::Backspace => Key::Backspace,
        ControlKey::Delete => Key::Delete,
        ControlKey::Home => Key::Home,
        ControlKey::End => Key::End,
        ControlKey::PageUp => Key::PageUp,
        ControlKey::PageDown => Key::PageDown,
        ControlKey::Left => Key::Left,
        ControlKey::Right => Key::Right,
        ControlKey::Up => Key::Up,
        ControlKey::Down => Key::Down,
    };
    Stroke {
        key,
        ctrl: press.ctrl,
        shift: press.shift,
    }
}

fn refused(error: ControlError) -> PilotError {
    tracing::debug!(%error, "action refusée par Windows ou par les gardes");
    match error {
        ControlError::NoWindow | ControlError::OwnWindow => PilotError::NoWindow,
        ControlError::Elevated => PilotError::Elevated,
        ControlError::NotInFront | ControlError::Elsewhere => PilotError::Covered,
        ControlError::UserActive => PilotError::UserActive,
        ControlError::Away => PilotError::Away,
        ControlError::Password => PilotError::Password,
        ControlError::Changed => PilotError::Changed,
        ControlError::Unsupported => PilotError::Unsupported,
        ControlError::Windows(_) | ControlError::Interrupted | ControlError::Blocked => {
            PilotError::Unavailable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(path: &str, family: Option<&str>) -> Program {
        Program {
            path: path.to_owned(),
            family: family.map(str::to_owned),
        }
    }

    #[test]
    fn should_match_program_when_only_case_differs() {
        // Arrange
        let source = AppSource::Shortcut {
            target: r"C:\Apps\Paint.exe".to_owned(),
            has_arguments: false,
        };

        // Act
        let matches = [r"c:\apps\PAINT.EXE", r"C:\Autre\Paint.exe"]
            .map(|path| runs(&program(path, None), &source));

        // Assert
        assert_eq!(matches, [true, false]);
    }

    #[test]
    fn should_match_store_app_by_its_package_when_path_varies() {
        // Arrange
        let source = AppSource::Package {
            family: "Microsoft.WindowsNotepad_8wekyb3d8bbwe".to_owned(),
        };
        let families = [Some("microsoft.windowsnotepad_8wekyb3d8bbwe"), None];

        // Act
        let matches = families.map(|family| runs(&program("Notepad.exe", family), &source));

        // Assert
        assert_eq!(matches, [true, false]);
    }
}
