//! Affichage d'une fenêtre sans lui donner le clavier.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowPos, ShowWindow,
};

/// Montre `window` au-dessus des autres, même masquée ou réduite, sans l'activer : ce que
/// l'utilisateur tape continue d'aller à l'application où il se trouve.
///
/// # Errors
///
/// Refus de Windows, par exemple si la fenêtre n'existe plus.
pub fn show_without_focus(window: HWND) -> windows_core::Result<()> {
    let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: aucun pointeur vers notre mémoire n'est passé ; une fenêtre disparue est refusée par
    // Windows. `ShowWindow` rend l'ancien état, pas un échec.
    unsafe {
        let _was_visible = ShowWindow(window, SW_SHOWNOACTIVATE);
        // Un programme en arrière-plan ne passe devant qu'en étant « toujours visible » un instant.
        SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, keep)?;
        SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, keep)
    }
}
