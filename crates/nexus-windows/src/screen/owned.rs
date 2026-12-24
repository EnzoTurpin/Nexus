//! Image des seules fenêtres d'une tâche (ADR-0023, D9) : tout ce qui n'est pas à elle est noirci.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, SM_CXSCREEN,
    SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

use super::pixels::copy_area;
use super::windows_seen::{HiddenWindows, Seen, is_cloaked, list_windows};
use super::{MAX_TRIES, ScreenError, ScreenImage};

const RGB_CHANNELS: usize = 3;

/// Fenêtre visible, de l'avant vers l'arrière.
#[derive(Clone, Copy, PartialEq)]
struct Layer {
    area: RECT,
    /// Elle appartient à la tâche.
    is_shown: bool,
}

/// Image de `part`, ou de toutes les fenêtres que `owns` reconnaît, et la zone de l'écran qu'elle montre.
pub(crate) fn capture_owned(
    part: Option<RECT>,
    owns: impl Fn(HWND) -> bool,
    fit: impl Fn(u32, u32) -> (u32, u32),
) -> Result<(ScreenImage, RECT), ScreenError> {
    for _ in 0..MAX_TRIES {
        let windows = list_windows()?;
        let shown = layers(&windows, &owns);
        let area = match part {
            Some(part) => part,
            None => bounds(&shown).ok_or(ScreenError::Empty)?,
        };
        let hidden = HiddenWindows::hide(&windows)?;
        // Deux images composées, comme pour l'écran entier.
        for _ in 0..2 {
            // SAFETY: l'appel ne prend aucun argument ; il attend seulement la composition suivante.
            unsafe { DwmFlush() }?;
        }
        let mut image = copy_area(area, &fit)?;
        let after = list_windows()?;
        // Une fenêtre déplacée pendant la copie serait mal noircie : on recommence.
        if hidden.covers(&after) && layers(&after, &owns) == shown {
            blacken(&mut image, area, &shown);
            return Ok((image, area));
        }
    }
    Err(ScreenError::NewWindow)
}

/// Fenêtres qui se voient, sauf celles de NEXUS, absentes de l'image, et les surcouches de tout l'écran.
fn layers(windows: &[Seen], owns: impl Fn(HWND) -> bool) -> Vec<Layer> {
    windows
        .iter()
        .filter(|seen| !seen.is_own())
        .map(Seen::window)
        .filter(|window| !is_cloaked(*window) && !is_screen_overlay(*window))
        .filter_map(|window| {
            Some(Layer {
                area: frame(window)?,
                is_shown: owns(window),
            })
        })
        .collect()
}

/// Vrai pour un voile transparent posé sur tout un écran, comme ceux des pilotes graphiques et des jeux : le
/// noircir cacherait la tâche entière. Une surcouche plus petite est noircie comme une fenêtre.
fn is_screen_overlay(window: HWND) -> bool {
    // SAFETY: aucun pointeur ; une fenêtre disparue rend zéro.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) }.cast_unsigned();
    let is_veil = [WS_EX_TRANSPARENT, WS_EX_LAYERED]
        .into_iter()
        .all(|wanted| usize::try_from(wanted.0).is_ok_and(|bits| style & bits != 0));
    is_veil && frame(window).is_some_and(|area| covers(area, main_screen()))
}

const fn covers(area: RECT, screen: RECT) -> bool {
    area.left <= screen.left
        && area.top <= screen.top
        && area.right >= screen.right
        && area.bottom >= screen.bottom
}

/// Écran principal : c'est là que se posent ces voiles.
fn main_screen() -> RECT {
    // SAFETY: constantes de Windows, sans pointeur.
    let [right, bottom] =
        [SM_CXSCREEN, SM_CYSCREEN].map(|metric| unsafe { GetSystemMetrics(metric) });
    RECT {
        left: 0,
        top: 0,
        right,
        bottom,
    }
}

/// Rectangle visible de `window`, sans son ombre quand Windows sait le dire.
fn frame(window: HWND) -> Option<RECT> {
    let mut area = RECT::default();
    // SAFETY: `area` est une variable locale de la taille annoncée, vivante pendant l'appel.
    let asked = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut area).cast::<c_void>(),
            size_of::<RECT>().try_into().unwrap_or(0),
        )
    };
    if asked.is_err() {
        // SAFETY: `area` est une variable locale vivante pendant l'appel.
        if let Err(error) = unsafe { GetWindowRect(window, &raw mut area) } {
            tracing::debug!(code = %error.code(), "fenêtre fermée pendant la capture");
            return None;
        }
    }
    Some(area)
}

/// Plus petit rectangle qui contient les fenêtres de la tâche, sans sortir des écrans.
fn bounds(layers: &[Layer]) -> Option<RECT> {
    let around = layers
        .iter()
        .filter(|layer| layer.is_shown)
        .map(|layer| layer.area)
        .reduce(|one, other| RECT {
            left: one.left.min(other.left),
            top: one.top.min(other.top),
            right: one.right.max(other.right),
            bottom: one.bottom.max(other.bottom),
        })?;
    let screens = all_screens();
    let area = RECT {
        left: around.left.max(screens.left),
        top: around.top.max(screens.top),
        right: around.right.min(screens.right),
        bottom: around.bottom.min(screens.bottom),
    };
    (area.left < area.right && area.top < area.bottom).then_some(area)
}

fn all_screens() -> RECT {
    // SAFETY: constantes de Windows, sans pointeur.
    let [left, top, width, height] = [
        SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
        SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN,
    ]
    .map(|metric| unsafe { GetSystemMetrics(metric) });
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Noircit dans `image`, qui montre `area`, tout ce qui n'est pas à la tâche.
fn blacken(image: &mut ScreenImage, area: RECT, layers: &[Layer]) {
    let Ok(width) = usize::try_from(image.width) else {
        return;
    };
    let mut is_shown = vec![false; image.rgb.len() / RGB_CHANNELS];
    // De l'arrière vers l'avant : la fenêtre du dessus décide.
    for layer in layers.iter().rev() {
        let columns = scaled(
            (layer.area.left, layer.area.right),
            (area.left, area.right),
            image.width,
            layer.is_shown,
        );
        let rows = scaled(
            (layer.area.top, layer.area.bottom),
            (area.top, area.bottom),
            image.height,
            layer.is_shown,
        );
        for row in rows {
            if let Some(points) =
                is_shown.get_mut(row * width + columns.start..row * width + columns.end)
            {
                points.fill(layer.is_shown);
            }
        }
    }
    let (points, _none_left) = image.rgb.as_chunks_mut::<RGB_CHANNELS>();
    for (point, is_shown) in points.iter_mut().zip(is_shown) {
        if !is_shown {
            *point = [0; RGB_CHANNELS];
        }
    }
}

/// Points de l'image couverts par `span`, dans une image de `length` points qui montre `seen`. Un point à
/// cheval sur deux fenêtres est noirci : une fenêtre de la tâche est rognée, une autre agrandie.
fn scaled(
    span: (i32, i32),
    seen: (i32, i32),
    length: u32,
    is_shown: bool,
) -> std::ops::Range<usize> {
    let total = i64::from(seen.1) - i64::from(seen.0);
    if total <= 0 {
        return 0..0;
    }
    let place = |edge: i32, up: bool| {
        let distance = (i64::from(edge) - i64::from(seen.0)).clamp(0, total) * i64::from(length);
        let point = if up {
            (distance + total - 1) / total
        } else {
            distance / total
        };
        usize::try_from(point).unwrap_or(0)
    };
    let (start, end) = (place(span.0, is_shown), place(span.1, !is_shown));
    start..end.max(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn layer(area: RECT, is_shown: bool) -> Layer {
        Layer { area, is_shown }
    }

    /// Points restés clairs d'une image blanche de 4 × 1 qui montre 4 × 1 pixels.
    fn left_visible(layers: &[Layer]) -> Vec<bool> {
        let mut image = ScreenImage {
            width: 4,
            height: 1,
            rgb: vec![255; 12],
        };
        blacken(&mut image, area(0, 0, 4, 1), layers);
        image
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .map(|point| *point == [255; 3])
            .collect()
    }

    #[test]
    fn should_blacken_window_in_front_when_it_belongs_to_another_app() {
        // Act
        let visible = left_visible(&[
            layer(area(3, 0, 9, 9), false),
            layer(area(0, 0, 4, 1), true),
        ]);

        // Assert
        assert_eq!(visible, [true, true, true, false]);
    }

    #[test]
    fn should_blacken_what_is_behind_when_task_window_is_smaller() {
        // Act
        let visible = left_visible(&[
            layer(area(1, 0, 3, 1), true),
            layer(area(0, 0, 4, 1), false),
        ]);

        // Assert
        assert_eq!(visible, [false, true, true, false]);
    }

    #[test]
    fn should_blacken_everything_when_no_window_is_known() {
        assert_eq!(left_visible(&[]), [false; 4]);
    }

    #[test]
    fn should_widen_other_windows_when_image_is_reduced() {
        // Arrange : 10 pixels vus sur 5 points ; la fenêtre va du pixel 3 au pixel 5.
        let (span, seen) = ((3, 5), (0, 10));

        // Act
        let covered = [true, false].map(|is_shown| scaled(span, seen, 5, is_shown));

        // Assert
        assert_eq!(covered, [2..2, 1..3]);
    }

    #[test]
    fn should_keep_only_full_screen_veils_when_judging_overlays() {
        // Arrange
        let screen = area(0, 0, 100, 50);

        // Act
        let covering = [area(0, 0, 100, 50), area(10, 0, 100, 50)].map(|veil| covers(veil, screen));

        // Assert
        assert_eq!(covering, [true, false]);
    }

    #[test]
    fn should_surround_dialog_when_it_exceeds_its_window() {
        // Act
        let around = bounds(&[
            layer(area(5, 5, 40, 20), true),
            layer(area(10, 10, 30, 30), true),
            layer(area(0, 0, 100, 100), false),
        ]);

        // Assert
        assert_eq!(around, Some(area(5, 5, 40, 30)));
    }
}
