//! Texte d'un PDF. Le format ne connaît que des signes posés sur une page : les espaces et les
//! lignes sont retrouvés d'après leur position.

use std::fmt::Write as _;

use hayro_interpret::font::{Glyph, GlyphRun, PositionedGlyph};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro_interpret::kurbo::{Affine, BezPath, Point, Rect, Vec2};
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};

use crate::{DocumentError, MAX_TEXT_BYTES};

/// Les largeurs d'une police sont données en millièmes de sa taille.
const UNITS: f64 = 1000.0;
/// Largeur d'un signe dont la police ne dit rien, en millièmes.
const DEFAULT_WIDTH: f32 = 500.0;
/// Écarts, en part de la taille du texte, à partir desquels deux signes sont séparés.
const WORD_GAP: f64 = 0.15;
const LINE_GAP: f64 = 0.5;

/// Texte de toutes les pages de `document`, chacune précédée de son numéro.
///
/// # Errors
///
/// [`DocumentError`].
pub(crate) fn text(document: Vec<u8>) -> Result<String, DocumentError> {
    let pdf = Pdf::new(document).map_err(load_error)?;
    let cache = InterpreterCache::new();
    let mut text = String::new();
    let mut has_text = false;
    for (index, page) in pdf.pages().iter().enumerate() {
        // Position et cadre fictifs : seul l'écart entre les signes compte.
        let mut context = Context::new(
            Affine::IDENTITY,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        let mut reader = PageReader::default();
        interpret_page(page, &mut context, &mut reader);
        let content = reader.readable();
        has_text |= content.is_some();
        push_page(&mut text, index + 1, content);
        if text.len() > MAX_TEXT_BYTES {
            return Err(DocumentError::TooLarge);
        }
    }
    if has_text {
        Ok(text)
    } else {
        Err(DocumentError::NoText)
    }
}

fn load_error(error: LoadPdfError) -> DocumentError {
    match error {
        LoadPdfError::Decryption(
            DecryptionError::PasswordProtected | DecryptionError::UnsupportedAlgorithm,
        ) => DocumentError::Protected,
        LoadPdfError::Decryption(DecryptionError::InvalidEncryption) | LoadPdfError::Invalid => {
            DocumentError::Damaged
        }
    }
}

fn push_page(text: &mut String, number: usize, content: Option<&str>) {
    let written = match content {
        // Un document ne peut pas imiter les repères de page de NEXUS.
        Some(content) => writeln!(
            text,
            "[Page {number}]\n{}",
            content.replace("[Page ", "(Page ")
        ),
        None => writeln!(
            text,
            "[Page {number} : aucun texte lisible, peut-être une image]"
        ),
    };
    debug_assert!(written.is_ok(), "écrire dans une chaîne n'échoue pas");
}

/// Fin du dernier signe lu.
#[derive(Clone, Copy)]
struct Pen {
    end: Point,
    /// Sens de l'écriture, de longueur 1.
    direction: Vec2,
    size: f64,
}

/// Lit les signes d'une page sans rien dessiner.
#[derive(Default)]
struct PageReader {
    text: String,
    pen: Option<Pen>,
    /// Place et longueur de la dernière série de signes.
    last_run: Option<(Affine, usize)>,
    known: usize,
    /// Signes dont le fichier ne dit pas à quelle lettre ils correspondent.
    unknown: usize,
}

impl PageReader {
    /// Texte de la page, sauf si elle n'en a pas ou s'il est surtout fait de signes inconnus.
    fn readable(&self) -> Option<&str> {
        let content = self.text.trim();
        (!content.is_empty() && self.known >= self.unknown).then_some(content)
    }

    fn read(&mut self, glyph: &PositionedGlyph<'_>, placement: Affine) {
        // Une page piégée peut répéter le même texte sans fin.
        if self.text.len() > MAX_TEXT_BYTES {
            return;
        }
        let width = match &**glyph {
            Glyph::Outline(outline) => outline.advance_width(),
            Glyph::Type3(drawn) => drawn.advance_width(),
        };
        let to_page = placement * glyph.transform();
        let start = to_page * Point::ZERO;
        let end = to_page * Point::new(f64::from(width.unwrap_or(DEFAULT_WIDTH)), 0.0);
        self.separate(start);
        self.pen = Some(Pen {
            end,
            direction: direction(end - start, self.pen),
            size: to_page.determinant().abs().sqrt() * UNITS,
        });
        match glyph.as_unicode() {
            Some(BfString::Char(character)) => self.text.push(character),
            Some(BfString::String(characters)) => self.text.push_str(&characters),
            None => {
                self.unknown += 1;
                self.text.push(char::REPLACEMENT_CHARACTER);
                return;
            }
        }
        self.known += 1;
    }

    /// Ajoute l'espace ou la fin de ligne qui sépare le dernier signe de celui posé en `start`.
    fn separate(&mut self, start: Point) {
        let Some(pen) = self.pen else {
            return;
        };
        let gap = start - pen.end;
        let along = gap.dot(pen.direction);
        let across = gap.cross(pen.direction).abs();
        // Revenir en arrière, c'est commencer une autre ligne ou une autre colonne.
        if across > pen.size * LINE_GAP || along < -pen.size {
            self.text.push('\n');
        } else if along > pen.size * WORD_GAP && !self.text.ends_with(char::is_whitespace) {
            self.text.push(' ');
        }
    }
}

/// Sens d'un signe d'après son avance, ou celui du signe précédent s'il n'avance pas.
fn direction(advance: Vec2, last: Option<Pen>) -> Vec2 {
    let length = advance.hypot();
    if length > 0.0 && length.is_finite() {
        advance / length
    } else {
        last.map_or(Vec2::new(1.0, 0.0), |pen| pen.direction)
    }
}

impl Device<'_> for PageReader {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}

    fn push_clip_path(&mut self, _: &ClipPath) {}

    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'_>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }

    /// Le texte invisible est lu aussi : c'est ainsi qu'un scan reconnu porte son texte.
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, mode: &DrawMode) {
        let place = run
            .glyphs()
            .first()
            .map(|glyph| (props.transform * glyph.transform(), run.glyphs().len()));
        // Un texte rempli puis contouré, pour paraître gras, arrive deux fois de suite.
        if matches!(mode, DrawMode::Stroke(_)) && place == self.last_run {
            return;
        }
        self.last_run = place;
        for glyph in run.glyphs() {
            self.read(glyph, props.transform);
        }
    }

    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
pub(crate) mod tests;
