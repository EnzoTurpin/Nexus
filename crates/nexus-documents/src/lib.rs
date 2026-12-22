//! Texte des PDF et des documents Word (ADR-0018, D10). Un document peut être piégé : l'extraction
//! tourne dans un processus à part, qui reçoit le document par son entrée, rend le texte par sa
//! sortie et dit l'issue par son code de fin.

use std::io::{Read, Write};

mod pdf;
mod serve;
mod word;

pub use serve::serve;

/// Taille maximale du texte rendu, en octets.
pub const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;

/// Formats lus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Pdf,
    /// `.docx` seulement : l'ancien `.doc` est un autre format.
    Word,
}

impl DocumentKind {
    /// Nom du format dans la ligne de commande du processus de lecture.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Word => "word",
        }
    }

    /// Format appelé `name` par [`Self::name`].
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Pdf, Self::Word]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// Raison pour laquelle un document ne donne pas de texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DocumentError {
    /// Pour Word, l'ancien format `.doc` renommé donne la même erreur : son enveloppe est la même.
    #[error("document protégé par un mot de passe")]
    Protected,
    /// Le plus souvent, des pages scannées.
    #[error("document sans texte")]
    NoText,
    #[error("texte trop long")]
    TooLarge,
    #[error("document abîmé")]
    Damaged,
}

impl DocumentError {
    /// Code de fin du processus de lecture. Un plantage de Rust donne 101, Windows de très grands
    /// nombres : aucun ne se confond avec ceux-ci.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Protected => 10,
            Self::NoText => 11,
            Self::TooLarge => 12,
            Self::Damaged => 13,
        }
    }

    /// Erreur qui a pour code `code`.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        [Self::Protected, Self::NoText, Self::TooLarge, Self::Damaged]
            .into_iter()
            .find(|error| i32::from(error.code()) == code)
    }
}

/// Texte de `document`, dans l'ordre où le fichier le donne.
///
/// # Errors
///
/// [`DocumentError`].
pub fn extract(kind: DocumentKind, document: Vec<u8>) -> Result<String, DocumentError> {
    let text = match kind {
        DocumentKind::Pdf => pdf::text(document),
        DocumentKind::Word => word::text(document),
    }?;
    if text.len() > MAX_TEXT_BYTES {
        return Err(DocumentError::TooLarge);
    }
    Ok(text)
}

/// Lit `input` en entier et écrit le texte du document dans `output`.
fn convert(
    kind: DocumentKind,
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), DocumentError> {
    let mut document = Vec::new();
    input
        .read_to_end(&mut document)
        .map_err(|_unreadable| DocumentError::Damaged)?;
    let text = extract(kind, document)?;
    output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
        .map_err(|_closed| DocumentError::Damaged)
}
