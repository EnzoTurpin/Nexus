//! Fenêtre d'une tâche, la seule où NEXUS agit.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, FindWindowExW, GA_ROOT, GA_ROOTOWNER, GUITHREADINFO, GetAncestor,
    GetForegroundWindow, GetGUIThreadInfo, GetLastActivePopup, GetWindowThreadProcessId, IsWindow,
    SetForegroundWindow, WindowFromPoint,
};
use windows::core::{BOOL, w};

use super::input::is_anything_held;
use super::program::{Process, Program};
use super::watch::UserWatch;
use super::{ControlError, ScreenPoint};
use crate::screen::{applications, chosen, class_name, list_windows};
use crate::session::is_away;

/// Début du nom des fenêtres de Chrome, d'Edge et des applications bâties dessus.
const WEB_CLASS: &str = "Chrome_WidgetWin";

/// Temps sans geste avant de prendre la main : après un clic sur « Autoriser », la main bouge encore.
const STILLNESS: Duration = Duration::from_millis(600);

/// Attentes avant de renoncer.
const MAX_WAITS: usize = 16;

#[allow(
    clippy::cast_possible_truncation,
    reason = "quelques dizaines d'octets"
)]
const GUI_THREAD_INFO_SIZE: u32 = size_of::<GUITHREADINFO>() as u32;

/// Fenêtre d'une tâche, choisie une fois. Ses boîtes de dialogue en font partie.
pub struct ControlledWindow {
    /// Adresse de la fenêtre : `HWND` ne passe pas d'un fil à l'autre.
    window: usize,
    /// Programme affiché dans la fenêtre.
    process: Process,
    /// Processus qui possède la fenêtre : pour une application du Store, un cadre de Windows.
    pub(super) owner_id: u32,
}

impl ControlledWindow {
    /// Fenêtre où l'utilisateur travaille : celle du premier plan ou, si c'est NEXUS, la première derrière.
    ///
    /// # Errors
    ///
    /// Aucune fenêtre, ou une fenêtre que NEXUS ne peut pas piloter.
    pub fn in_use() -> Result<Self, ControlError> {
        let window = chosen(&list_windows()?).ok_or(ControlError::NoWindow)?;
        Self::new(root_owner(window))
    }

    /// Fenêtre la plus en avant dont `is_wanted` reconnaît le programme.
    ///
    /// # Errors
    ///
    /// [`ControlError::NoWindow`] si aucune n'est ouverte ; [`ControlError::Elevated`] si la seule l'est en
    /// administrateur.
    pub fn of(is_wanted: impl Fn(&Program) -> bool) -> Result<Self, ControlError> {
        let mut refusal = ControlError::NoWindow;
        for window in applications(&list_windows()?) {
            // Une fenêtre fermée entre-temps, ou d'un programme protégé : la suivante peut convenir.
            match Self::readable(root_owner(window)) {
                Ok((found, program)) if is_wanted(&program) => {
                    if found.process.is_elevated()? {
                        refusal = ControlError::Elevated;
                    } else {
                        return Ok(found);
                    }
                }
                Ok(_) => {}
                Err(error) => tracing::debug!(%error, "fenêtre ignorée"),
            }
        }
        Err(refusal)
    }

    fn readable(window: HWND) -> Result<(Self, Program), ControlError> {
        let found = Self::open(window)?;
        let program = found.program()?;
        Ok((found, program))
    }

    pub(super) fn new(window: HWND) -> Result<Self, ControlError> {
        let found = Self::open(window)?;
        if found.process.is_elevated()? {
            return Err(ControlError::Elevated);
        }
        Ok(found)
    }

    fn open(window: HWND) -> Result<Self, ControlError> {
        let process_id = process_of(window).ok_or(ControlError::NoWindow)?;
        if process_id == std::process::id() {
            return Err(ControlError::OwnWindow);
        }
        Ok(Self {
            window: window.0.expose_provenance(),
            process: Process::open(shown_process(window, process_id)?)?,
            owner_id: process_id,
        })
    }

    /// Programme de la fenêtre.
    ///
    /// # Errors
    ///
    /// Refus de Windows.
    pub fn program(&self) -> Result<Program, ControlError> {
        self.process.program()
    }

    /// Met la fenêtre devant. Windows ne l'accepte que si NEXUS y est, par exemple juste après un clic
    /// dans sa fenêtre.
    ///
    /// # Errors
    ///
    /// [`ControlError::NotInFront`] si Windows refuse.
    pub fn bring_to_front(&self) -> Result<(), ControlError> {
        // SAFETY: aucun pointeur vers notre mémoire ; une fenêtre disparue est refusée par Windows. Une boîte
        // de dialogue ouverte passe devant la fenêtre qu'elle bloque.
        if unsafe { SetForegroundWindow(GetLastActivePopup(self.handle())) }.as_bool() {
            Ok(())
        } else {
            Err(ControlError::NotInFront)
        }
    }

    /// Prend la main : met la fenêtre devant, attend que l'utilisateur ait lâché la souris et le clavier, puis
    /// surveille ses gestes. Bloque jusqu'à une dizaine de secondes ; `is_cancelled` est relu à chaque essai.
    ///
    /// # Errors
    ///
    /// [`ControlError::UserActive`] si l'utilisateur continue de se servir du PC.
    pub fn take_over(&self, is_cancelled: impl Fn() -> bool) -> Result<UserWatch, ControlError> {
        self.bring_to_front()?;
        for _ in 0..MAX_WAITS {
            if is_cancelled() {
                return Err(ControlError::Interrupted);
            }
            let watch = UserWatch::start()?;
            std::thread::sleep(STILLNESS);
            if !watch.has_moved() && !is_anything_held() {
                self.ready(&watch)?;
                return Ok(watch);
            }
        }
        Err(ControlError::UserActive)
    }

    /// Vrai si la fenêtre affiche une page web, comme un navigateur ou une application bâtie dessus : Entrée
    /// peut y envoyer un message.
    #[must_use]
    pub fn shows_web(&self) -> bool {
        if class_name(self.handle()).starts_with(WEB_CLASS) {
            return true;
        }
        let mut is_web = false;
        let target = LPARAM((&raw mut is_web).expose_provenance().cast_signed());
        // SAFETY: l'appel est synchrone : `is_web` vit pendant toute l'énumération, et `find_web` est seule
        // à s'en servir. La valeur rendue n'a pas de sens pour cet appel.
        let _unused = unsafe { EnumChildWindows(Some(self.handle()), Some(find_web), target) };
        is_web
    }

    pub(super) fn handle(&self) -> HWND {
        Self::handle_at(self.window)
    }

    /// Adresse de la fenêtre, qui passe d'un fil à l'autre.
    pub(super) const fn address(&self) -> usize {
        self.window
    }

    pub(super) fn handle_at(address: usize) -> HWND {
        HWND(std::ptr::with_exposed_provenance_mut(address))
    }

    /// Vérifie, juste avant une action, que rien n'a changé : session ouverte, utilisateur au repos,
    /// fenêtre devant.
    ///
    /// # Errors
    ///
    /// Ce qui a changé.
    pub fn ready(&self, watch: &UserWatch) -> Result<(), ControlError> {
        if is_away() {
            return Err(ControlError::Away);
        }
        if watch.has_moved() {
            return Err(ControlError::UserActive);
        }
        // SAFETY: Windows accepte une fenêtre disparue, et le dit.
        if !unsafe { IsWindow(Some(self.handle())) }.as_bool() {
            return Err(ControlError::NoWindow);
        }
        // SAFETY: aucun argument ; la fenêtre peut être nulle, et n'est alors pas à la tâche.
        if self.owns(unsafe { GetForegroundWindow() }) {
            Ok(())
        } else {
            Err(ControlError::NotInFront)
        }
    }

    /// Vérifie que la fenêtre de la tâche, et pas une autre posée dessus, recevrait un clic à `point`.
    pub(super) fn holds(&self, point: ScreenPoint) -> Result<(), ControlError> {
        let point = POINT {
            x: point.x,
            y: point.y,
        };
        // SAFETY: le point est passé par valeur.
        if self.owns(unsafe { WindowFromPoint(point) }) {
            Ok(())
        } else {
            Err(ControlError::Elsewhere)
        }
    }

    pub(super) fn owns(&self, window: HWND) -> bool {
        // La page d'une application web est une fenêtre d'un autre processus, posée dans la sienne : seule
        // compte la fenêtre qui la contient.
        // SAFETY: aucun pointeur ; une fenêtre disparue rend une fenêtre nulle, qui n'a pas de processus.
        let top = unsafe { GetAncestor(window, GA_ROOT) };
        process_of(top) == Some(self.owner_id)
            && (root_owner(window) == self.handle()
                || opener(top).is_some_and(|opener| root_owner(opener) == self.handle()))
    }
}

/// Lève le drapeau que désigne `target` si `child` affiche une page web.
extern "system" fn find_web(child: HWND, target: LPARAM) -> BOOL {
    let is_web = class_name(child).starts_with(WEB_CLASS);
    if is_web {
        let target = std::ptr::with_exposed_provenance_mut::<bool>(target.0.cast_unsigned());
        // SAFETY: `target` vient de `shows_web`, qui attend la fin de l'énumération et n'y touche pas
        // entre-temps.
        unsafe { *target = true };
    }
    (!is_web).into()
}

/// Fenêtre qui a ouvert `popup`, si c'est un menu ou une liste déroulante : Windows ne les rattache pas à
/// elle, et seul leur fil d'exécution le dit.
fn opener(popup: HWND) -> Option<HWND> {
    let class = class_name(popup);
    let is_menu = class == "#32768";
    if !is_menu && class != "ComboLBox" {
        return None;
    }
    // SAFETY: aucun pointeur ; une fenêtre disparue rend le fil 0.
    let thread = unsafe { GetWindowThreadProcessId(popup, None) };
    // Le fil 0 désignerait celui du premier plan, quel qu'il soit.
    if thread == 0 {
        return None;
    }
    let mut state = GUITHREADINFO {
        cbSize: GUI_THREAD_INFO_SIZE,
        ..Default::default()
    };
    // SAFETY: `state` annonce sa taille et vit pendant l'appel.
    if let Err(error) = unsafe { GetGUIThreadInfo(thread, &raw mut state) } {
        tracing::debug!(code = %error.code(), "menu sans fenêtre connue");
        return None;
    }
    let opener = if is_menu {
        state.hwndMenuOwner
    } else {
        state.hwndActive
    };
    (!opener.is_invalid()).then_some(opener)
}

/// Processus du programme affiché : le cadre d'une application du Store appartient à Windows.
fn shown_process(window: HWND, owner_id: u32) -> Result<u32, ControlError> {
    if class_name(window) != "ApplicationFrameWindow" {
        return Ok(owner_id);
    }
    // SAFETY: textes constants terminés par un zéro.
    let content =
        unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), None) }?;
    process_of(content).ok_or(ControlError::NoWindow)
}

/// Fenêtre principale à laquelle `window` appartient : une boîte de dialogue rend celle qui l'a ouverte.
fn root_owner(window: HWND) -> HWND {
    // SAFETY: aucun pointeur ; une fenêtre disparue rend une fenêtre nulle.
    unsafe { GetAncestor(window, GA_ROOTOWNER) }
}

fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0_u32;
    // SAFETY: `process` est une variable locale, vivante pendant l'appel.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    (thread != 0 && process != 0).then_some(process)
}
