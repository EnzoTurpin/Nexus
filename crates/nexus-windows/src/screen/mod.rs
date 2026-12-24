//! Image de l'écran où l'utilisateur travaille, sans les fenêtres de NEXUS (ADR-0022).

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
};

pub(crate) use owned::capture_owned;
use pixels::copy_area;
use windows_seen::HiddenWindows;
pub(crate) use windows_seen::{applications, chosen, class_name, list_windows};

mod owned;
mod pixels;
mod windows_seen;

/// Essais avant d'abandonner, si des fenêtres de NEXUS s'ouvrent pendant la capture.
const MAX_TRIES: usize = 3;

/// Image d'un écran, trois octets par point : rouge, vert, bleu. Pas de `Debug` : ce qu'elle montre est
/// personnel.
pub struct ScreenImage {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Échec d'une capture.
#[derive(Debug, thiserror::Error)]
pub enum ScreenError {
    #[error("Windows refuse l'image de l'écran ({})", .0.code())]
    Refused(#[from] windows_core::Error),
    /// Une fenêtre de NEXUS serait visible sur l'image.
    #[error("fenêtre de NEXUS impossible à écarter de l'image ({})", .0.code())]
    OwnWindow(#[source] windows_core::Error),
    #[error("fenêtre de NEXUS apparue pendant la capture")]
    NewWindow,
    #[error("écran sans taille")]
    Empty,
}

/// Prend une image de l'écran où se trouve la fenêtre de l'utilisateur, à la taille que `fit` donne pour
/// la largeur et la hauteur de cet écran. Les fenêtres de ce programme n'y figurent pas : on y voit ce
/// qu'elles cachent.
///
/// # Errors
///
/// [`ScreenError`] si Windows refuse, par exemple quand il affiche une demande d'élévation.
pub fn capture_screen(fit: impl Fn(u32, u32) -> (u32, u32)) -> Result<ScreenImage, ScreenError> {
    for _ in 0..MAX_TRIES {
        let windows = list_windows()?;
        let area = monitor_area(chosen(&windows))?;
        let hidden = HiddenWindows::hide(&windows)?;
        // Deux images composées : la première peut être commencée avant le retrait des fenêtres.
        for _ in 0..2 {
            // SAFETY: l'appel ne prend aucun argument ; il attend seulement la composition suivante.
            unsafe { DwmFlush() }?;
        }
        let image = copy_area(area, &fit)?;
        if hidden.covers(&list_windows()?) {
            return Ok(image);
        }
        // La fenêtre de NEXUS s'est ouverte entre-temps et peut figurer sur l'image : on recommence.
    }
    Err(ScreenError::NewWindow)
}

/// Rectangle de l'écran qui contient `window`, ou de l'écran principal.
fn monitor_area(window: Option<HWND>) -> Result<RECT, ScreenError> {
    // SAFETY: aucun pointeur n'est passé ; à défaut, Windows rend l'écran principal.
    let monitor = unsafe {
        window.map_or_else(
            || MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            |window| MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY),
        )
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>()
            .try_into()
            .map_err(|_| ScreenError::Empty)?,
        ..Default::default()
    };
    // SAFETY: `info` est une variable locale qui annonce sa taille, vivante pendant l'appel.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }.ok()?;
    Ok(info.rcMonitor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'image n'est ni enregistrée ni montrée : seules sa taille et la présence de couleurs sont lues.
    #[test]
    #[ignore = "demande une session Windows ouverte et déverrouillée"]
    fn should_capture_requested_size_when_session_is_unlocked() {
        // Act
        let image = capture_screen(|width, height| (width / 2, height / 2)).expect("image prise");

        // Assert
        let points = usize::try_from(image.width * image.height).expect("taille lisible");
        assert_eq!(image.rgb.len(), points * 3);
        assert!(image.rgb.iter().any(|value| *value != 0));
    }
}
