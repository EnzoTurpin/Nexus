//! Copie d'une partie du bureau, par GDI.

use std::ffi::c_void;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HALFTONE, HBITMAP, HDC, ReleaseDC,
    SRCCOPY, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
};

use super::{ScreenError, ScreenImage};

const BYTES_PER_PIXEL: usize = 4;

/// Accès en lecture à tout le bureau, rendu à l'abandon.
struct DesktopDc(HDC);

impl Drop for DesktopDc {
    fn drop(&mut self) {
        // SAFETY: le contexte vient de `GetDC(None)` et n'est rendu qu'ici.
        if unsafe { ReleaseDC(None, self.0) } == 0 {
            tracing::debug!("contexte du bureau non rendu");
        }
    }
}

/// Contexte de dessin en mémoire, détruit à l'abandon.
struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: le contexte vient de `CreateCompatibleDC` et n'est détruit qu'ici.
        if !unsafe { DeleteDC(self.0) }.as_bool() {
            tracing::debug!("contexte de dessin non détruit");
        }
    }
}

/// Image en mémoire et ses points, détruits à l'abandon.
struct Bitmap {
    handle: HBITMAP,
    bits: *const u8,
    bytes: usize,
}

impl Bitmap {
    /// Image vide de `width` × `height`, quatre octets par point, première ligne en haut.
    fn new(width: i32, height: i32) -> Result<Self, ScreenError> {
        let points = usize::try_from(width)
            .ok()
            .zip(usize::try_from(height).ok());
        let bytes = points
            .and_then(|(width, height)| width.checked_mul(height)?.checked_mul(BYTES_PER_PIXEL))
            .filter(|bytes| *bytes > 0)
            .ok_or(ScreenError::Empty)?;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>()
                    .try_into()
                    .map_err(|_| ScreenError::Empty)?,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: `info` et `bits` sont des variables locales vivantes pendant l'appel ; Windows alloue
        // les points, qui vivent autant que l'image.
        let handle = unsafe {
            CreateDIBSection(
                None,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }?;
        Ok(Self {
            handle,
            bits: bits.cast_const().cast(),
            bytes,
        })
    }

    /// Points de l'image, sans l'octet inutilisé, du bleu-vert-rouge de Windows au rouge-vert-bleu.
    fn to_rgb(&self) -> Vec<u8> {
        // SAFETY: Windows a alloué `bytes` octets pour cette image encore vivante, et le dessin est fini :
        // l'appelant a attendu `GdiFlush`.
        let points = unsafe { std::slice::from_raw_parts(self.bits, self.bytes) };
        let (points, _none_left) = points.as_chunks::<BYTES_PER_PIXEL>();
        points
            .iter()
            .flat_map(|[blue, green, red, _unused]| [*red, *green, *blue])
            .collect()
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: l'image vient de `CreateDIBSection`, n'est détruite qu'ici, et n'est plus choisie dans
        // un contexte : celui de `copy_area` est détruit avant elle.
        if !unsafe { DeleteObject(self.handle.into()) }.as_bool() {
            tracing::debug!("image non détruite");
        }
    }
}

/// Copie `area` du bureau, à la taille que donne `fit`.
pub(super) fn copy_area(
    area: RECT,
    fit: impl Fn(u32, u32) -> (u32, u32),
) -> Result<ScreenImage, ScreenError> {
    let (source_width, source_height) = (area.right - area.left, area.bottom - area.top);
    let positive = |length: i32| u32::try_from(length).map_err(|_| ScreenError::Empty);
    let (width, height) = fit(positive(source_width)?, positive(source_height)?);
    let signed = |length: u32| i32::try_from(length).map_err(|_| ScreenError::Empty);
    let (target_width, target_height) = (signed(width)?, signed(height)?);
    let bitmap = Bitmap::new(target_width, target_height)?;
    // SAFETY: sans fenêtre, le contexte est celui du bureau entier ; nul, il est refusé juste après.
    let desktop = DesktopDc(unsafe { GetDC(None) });
    // SAFETY: le contexte du bureau est ouvert ; nul, celui en mémoire est refusé juste après.
    let memory = MemoryDc(unsafe { CreateCompatibleDC(Some(desktop.0)) });
    if desktop.0.is_invalid() || memory.0.is_invalid() {
        return Err(windows_core::Error::from_thread().into());
    }
    // SAFETY: les deux contextes et l'image sont vivants ; l'image reçoit au plus sa propre taille.
    unsafe {
        if SelectObject(memory.0, bitmap.handle.into()).is_invalid() {
            return Err(windows_core::Error::from_thread().into());
        }
        // Moyenne des points réduits, pour garder le texte lisible ; sans elle, l'image reste juste.
        if SetStretchBltMode(memory.0, HALFTONE) == 0
            || !SetBrushOrgEx(memory.0, 0, 0, None).as_bool()
        {
            tracing::debug!("image de l'écran réduite sans moyenne");
        }
        StretchBlt(
            memory.0,
            0,
            0,
            target_width,
            target_height,
            Some(desktop.0),
            area.left,
            area.top,
            source_width,
            source_height,
            SRCCOPY | CAPTUREBLT,
        )
        .ok()?;
        GdiFlush().ok()?;
    }
    drop(memory);
    Ok(ScreenImage {
        width,
        height,
        rgb: bitmap.to_rgb(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_refuse_bitmap_when_screen_has_no_size() {
        // Act
        let bitmap = Bitmap::new(0, 10);

        // Assert
        assert!(matches!(bitmap, Err(ScreenError::Empty)));
    }

    #[test]
    fn should_start_black_when_bitmap_is_created() {
        // Arrange
        let bitmap = Bitmap::new(2, 1).expect("image créée");

        // Act
        let rgb = bitmap.to_rgb();

        // Assert
        assert_eq!(rgb, [0; 6]);
    }
}
