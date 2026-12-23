//! Détecte que l'utilisateur touche à la souris ou au clavier pendant une tâche. Ce qu'il tape n'est ni lu
//! ni gardé : seul compte le fait qu'il a bougé.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOWS_HOOK_ID, WM_MOUSEMOVE, WM_QUIT,
};

use super::ControlError;

/// Marque nos propres événements, pour ne pas les prendre pour ceux de l'utilisateur.
pub(super) const OWN_EVENT: usize = 0x4E45_5855;

/// Déplacement de la souris, en pixels, en deçà duquel c'est une vibration du bureau.
const TREMOR: u32 = 10;

thread_local! {
    /// Levé dès que l'utilisateur agit. Windows appelle les fonctions de ce module sur le fil qui les a
    /// posées.
    static MOVED: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    /// Où la souris était avant que l'utilisateur ne la bouge.
    static REST: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
}

/// Surveillance en cours, arrêtée à l'abandon.
pub struct UserWatch {
    moved: Arc<AtomicBool>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl UserWatch {
    /// Commence la surveillance.
    ///
    /// # Errors
    ///
    /// Refus de Windows : sans surveillance, aucune action n'est possible.
    pub fn start() -> Result<Self, ControlError> {
        let moved = Arc::new(AtomicBool::new(false));
        let raised = Arc::clone(&moved);
        let (ready, started) = channel();
        let thread = std::thread::spawn(move || watch(raised, &ready));
        let thread_id = started.recv().map_err(|_| ControlError::Interrupted)??;
        Ok(Self {
            moved,
            thread_id,
            thread: Some(thread),
        })
    }

    /// Vrai dès que l'utilisateur a touché à la souris ou au clavier, ou si la surveillance s'est arrêtée.
    #[must_use]
    pub fn has_moved(&self) -> bool {
        self.moved.load(Ordering::Acquire)
            || self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for UserWatch {
    fn drop(&mut self) {
        // SAFETY: aucun pointeur ; un fil déjà fini est refusé par Windows.
        let asked = unsafe {
            PostThreadMessageW(
                self.thread_id,
                WM_QUIT,
                WPARAM::default(),
                LPARAM::default(),
            )
        };
        if let Err(error) = asked {
            tracing::debug!(code = %error.code(), "surveillance déjà arrêtée");
            return;
        }
        if self
            .thread
            .take()
            .is_some_and(|thread| thread.join().is_err())
        {
            tracing::warn!("surveillance de la souris et du clavier mal terminée");
        }
    }
}

/// Fonction posée sur la souris ou le clavier, retirée à l'abandon.
struct Hook(HHOOK);

impl Hook {
    fn set(
        kind: WINDOWS_HOOK_ID,
        called: unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT,
    ) -> windows::core::Result<Self> {
        // SAFETY: `called` a la forme attendue et vit autant que le programme ; ces deux sortes s'exécutent
        // dans ce programme, sans module à nommer.
        unsafe { SetWindowsHookExW(kind, Some(called), None, 0) }.map(Self)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: vient de `SetWindowsHookExW` et n'est retirée qu'ici.
        if let Err(error) = unsafe { UnhookWindowsHookEx(self.0) } {
            tracing::warn!(code = %error.code(), "surveillance non retirée");
        }
    }
}

fn watch(moved: Arc<AtomicBool>, ready: &Sender<Result<u32, ControlError>>) {
    MOVED.set(Some(moved));
    let mut message = MSG::default();
    // Crée la file de messages du fil, sans quoi l'arrêt demandé aussitôt serait perdu.
    // SAFETY: `message` est une variable locale vivante pendant l'appel.
    let _is_waiting = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    let hooks = place().and_then(|()| {
        Ok([
            Hook::set(WH_MOUSE_LL, on_mouse)?,
            Hook::set(WH_KEYBOARD_LL, on_key)?,
        ])
    });
    let (answer, _hooks) = match hooks {
        // SAFETY: aucun argument.
        Ok(hooks) => (Ok(unsafe { GetCurrentThreadId() }), Some(hooks)),
        Err(error) => (Err(error.into()), None),
    };
    let is_watching = answer.is_ok();
    if ready.send(answer).is_err() || !is_watching {
        return;
    }
    // SAFETY: `message` est une variable locale vivante pendant l'appel. Zéro : `WM_QUIT` ; négatif : erreur.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {}
}

/// Retient où est la souris.
fn place() -> windows::core::Result<()> {
    let mut at = POINT::default();
    // SAFETY: `at` est une variable locale vivante pendant l'appel.
    unsafe { GetCursorPos(&raw mut at) }?;
    REST.set(at);
    Ok(())
}

fn raise() {
    MOVED.with_borrow(|moved| {
        if let Some(moved) = moved {
            moved.store(true, Ordering::Release);
        }
    });
}

/// Vrai si la souris est partie de `rest` par un geste, pas par une vibration.
const fn is_gesture(rest: POINT, now: POINT) -> bool {
    rest.x.abs_diff(now.x) > TREMOR || rest.y.abs_diff(now.y) > TREMOR
}

extern "system" fn on_mouse(code: i32, kind: WPARAM, event: LPARAM) -> LRESULT {
    if code == HC_ACTION.cast_signed() {
        let event = std::ptr::with_exposed_provenance::<MSLLHOOKSTRUCT>(event.0.cast_unsigned());
        // SAFETY: pour ce code, Windows passe un pointeur valide vers cette structure pendant l'appel.
        let (now, mark) = unsafe { ((*event).pt, (*event).dwExtraInfo) };
        let is_move = u32::try_from(kind.0).is_ok_and(|kind| kind == WM_MOUSEMOVE);
        if mark == OWN_EVENT {
            REST.set(now);
        } else if !is_move || is_gesture(REST.get(), now) {
            raise();
        }
    }
    // SAFETY: transmet l'appel tel que Windows l'a fait.
    unsafe { CallNextHookEx(None, code, kind, event) }
}

extern "system" fn on_key(code: i32, kind: WPARAM, event: LPARAM) -> LRESULT {
    if code == HC_ACTION.cast_signed() {
        let event = std::ptr::with_exposed_provenance::<KBDLLHOOKSTRUCT>(event.0.cast_unsigned());
        // SAFETY: pour ce code, Windows passe un pointeur valide vers cette structure pendant l'appel.
        if unsafe { (*event).dwExtraInfo } != OWN_EVENT {
            raise();
        }
    }
    // SAFETY: transmet l'appel tel que Windows l'a fait.
    unsafe { CallNextHookEx(None, code, kind, event) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REST: POINT = POINT { x: 100, y: 100 };

    #[test]
    fn should_ignore_move_when_desk_only_trembles() {
        // Act
        let gesture = is_gesture(REST, POINT { x: 110, y: 90 });

        // Assert
        assert!(!gesture);
    }

    #[test]
    fn should_see_gesture_when_mouse_leaves_its_place() {
        // Act
        let gesture = is_gesture(REST, POINT { x: 100, y: 111 });

        // Assert
        assert!(gesture);
    }
}
