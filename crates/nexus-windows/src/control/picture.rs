//! Image de la fenêtre d'une tâche, et passage de ses points à ceux de l'écran.

use windows::Win32::Foundation::RECT;

use super::target::ControlledWindow;
use super::watch::UserWatch;
use super::{ControlError, ScreenPoint};
use crate::screen::{ScreenImage, capture_owned};

/// Ce qu'une image montre de l'écran : ses points se comptent depuis son coin en haut à gauche.
#[derive(Clone, Copy)]
pub struct PictureFrame {
    area: RECT,
    width: u32,
    height: u32,
}

/// Rectangle d'une image, en points : le second coin n'en fait pas partie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicturePart {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl PictureFrame {
    /// Pixel de l'écran affiché au point (`x`, `y`) de l'image ; rien s'il en sort.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<ScreenPoint> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(ScreenPoint {
            x: middle(x, self.width, self.area.left, self.area.right)?,
            y: middle(y, self.height, self.area.top, self.area.bottom)?,
        })
    }

    fn part(&self, part: PicturePart) -> Option<RECT> {
        let PicturePart {
            left,
            top,
            right,
            bottom,
        } = part;
        if left >= right || top >= bottom || right > self.width || bottom > self.height {
            return None;
        }
        let (from, to) = (self.at(left, top)?, self.at(right - 1, bottom - 1)?);
        Some(RECT {
            left: from.x,
            top: from.y,
            right: to.x + 1,
            bottom: to.y + 1,
        })
    }
}

/// Pixel au milieu du point `point` d'une image de `length` points, qui va du pixel `start` au pixel `end`.
fn middle(point: u32, length: u32, start: i32, end: i32) -> Option<i32> {
    let span = i64::from(end) - i64::from(start);
    let offset = (2 * i64::from(point) + 1) * span / (2 * i64::from(length));
    i32::try_from(i64::from(start) + offset).ok()
}

impl ControlledWindow {
    /// Image de la fenêtre, avec ses menus et ses boîtes de dialogue, à la taille que donne `fit`. Tout ce qui
    /// n'est pas à elle est noirci.
    ///
    /// # Errors
    ///
    /// Fenêtre plus devant, utilisateur qui reprend la main, ou image refusée par Windows.
    pub fn picture(
        &self,
        fit: impl Fn(u32, u32) -> (u32, u32),
        watch: &UserWatch,
    ) -> Result<(ScreenImage, PictureFrame), ControlError> {
        self.captured(None, fit, watch)
    }

    /// Image agrandie de la partie `part` d'une image précédente, `frame`.
    ///
    /// # Errors
    ///
    /// Celles de [`Self::picture`], et [`ControlError::Unsupported`] si `part` sort de l'image.
    pub fn enlarged(
        &self,
        part: PicturePart,
        frame: &PictureFrame,
        fit: impl Fn(u32, u32) -> (u32, u32),
        watch: &UserWatch,
    ) -> Result<ScreenImage, ControlError> {
        let area = frame.part(part).ok_or(ControlError::Unsupported)?;
        Ok(self.captured(Some(area), fit, watch)?.0)
    }

    fn captured(
        &self,
        part: Option<RECT>,
        fit: impl Fn(u32, u32) -> (u32, u32),
        watch: &UserWatch,
    ) -> Result<(ScreenImage, PictureFrame), ControlError> {
        self.ready(watch)?;
        let (image, area) = capture_owned(part, |window| self.owns(window), fit)?;
        // Verrouillé entre-temps, ou une autre fenêtre devant : l'image ne sort pas.
        self.ready(watch)?;
        let frame = PictureFrame {
            area,
            width: image.width,
            height: image.height,
        };
        Ok((image, frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image de 100 × 50 points d'une fenêtre de 200 × 100 pixels, sur un écran à gauche du principal.
    const FRAME: PictureFrame = PictureFrame {
        area: RECT {
            left: -200,
            top: 40,
            right: 0,
            bottom: 140,
        },
        width: 100,
        height: 50,
    };

    #[test]
    fn should_aim_at_middle_of_point_when_image_is_reduced() {
        // Act
        let points = [FRAME.at(0, 0), FRAME.at(99, 49)];

        // Assert
        assert_eq!(
            points,
            [
                Some(ScreenPoint { x: -199, y: 41 }),
                Some(ScreenPoint { x: -1, y: 139 })
            ]
        );
    }

    #[test]
    fn should_give_no_pixel_when_point_is_outside() {
        assert_eq!([FRAME.at(100, 0), FRAME.at(0, 50)], [None; 2]);
    }

    #[test]
    fn should_give_no_area_when_part_is_empty_or_outside() {
        // Arrange
        let part = |left, right| PicturePart {
            left,
            top: 0,
            right,
            bottom: 10,
        };

        // Act
        let areas = [part(5, 5), part(9, 3), part(0, 101)].map(|part| FRAME.part(part));

        // Assert
        assert_eq!(areas, [None; 3]);
    }

    #[test]
    fn should_stay_within_window_when_part_is_whole_image() {
        // Act
        let area = FRAME.part(PicturePart {
            left: 0,
            top: 0,
            right: 100,
            bottom: 50,
        });

        // Assert
        assert_eq!(
            area,
            Some(RECT {
                left: -199,
                top: 41,
                right: 0,
                bottom: 140
            })
        );
    }
}
