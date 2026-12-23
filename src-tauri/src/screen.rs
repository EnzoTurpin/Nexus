//! Image de l'écran prise par Windows (ADR-0022), appelée seulement depuis Rust.

use nexus_session::{CaptureError, ScreenCapturer, Screenshot, fitted_size};

/// Écran du PC.
pub struct WindowsScreen;

impl ScreenCapturer for WindowsScreen {
    fn capture(&self) -> Result<Screenshot, CaptureError> {
        if nexus_windows::is_away() {
            return Err(CaptureError::Away);
        }
        let image = nexus_windows::capture_screen(fitted_size).map_err(|error| {
            tracing::warn!(%error, "écran non capturé");
            CaptureError::Unavailable
        })?;
        // Verrouillé entre-temps : l'image peut montrer l'écran de verrouillage, elle ne part pas.
        if nexus_windows::is_away() {
            return Err(CaptureError::Away);
        }
        Ok(Screenshot {
            width: image.width,
            height: image.height,
            rgb: image.rgb,
        })
    }
}
