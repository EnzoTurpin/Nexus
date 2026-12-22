//! Texte d'un document Word (`.docx`) : une archive ZIP dont quelques parties, en XML, portent le
//! texte. Rien n'est extrait sur le disque ; images, macros et liens ne sont pas ouverts.

use std::io::{Cursor, Read as _};

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use zip::ZipArchive;

use crate::{DocumentError, MAX_TEXT_BYTES};

/// Taille totale des parties une fois décompressées : une archive piégée gonfle sans fin.
const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;

/// Début des documents chiffrés par Office, et des anciens `.doc`.
const COMPOUND_FILE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Début du nom des parties lues, dans l'ordre où leur texte est rendu.
const PARTS: [&str; 5] = [
    "word/header",
    "word/document",
    "word/footer",
    "word/footnotes",
    "word/endnotes",
];

/// Éléments ignorés avec leur contenu : version de secours, qui répète le texte pour les anciens
/// Word, ancienne place d'un texte déplacé et ancienne mise en forme, en suivi des modifications, et
/// réglages d'un paragraphe, dont les taquets et la marque de fin masquée ne sont pas du texte.
const SKIPPED: [&str; 4] = ["Fallback", "moveFrom", "rPrChange", "pPr"];

/// Texte de `document` : en-têtes, corps, pieds de page puis notes.
///
/// # Errors
///
/// [`DocumentError`].
pub(crate) fn text(document: Vec<u8>) -> Result<String, DocumentError> {
    if document.starts_with(COMPOUND_FILE) {
        return Err(DocumentError::Protected);
    }
    let mut archive =
        ZipArchive::new(Cursor::new(document)).map_err(|_invalid| DocumentError::Damaged)?;
    let names = part_names(&archive)?;
    if !names.iter().any(|name| name.starts_with("word/document")) {
        return Err(DocumentError::Damaged);
    }
    let mut budget = MAX_XML_BYTES;
    let mut reader = PartReader::default();
    for name in names {
        let xml = part(&mut archive, &name, &mut budget)?;
        reader.read(&xml)?;
    }
    let text = reader.text.trim();
    if text.is_empty() {
        return Err(DocumentError::NoText);
    }
    Ok(text.to_owned())
}

/// Noms des parties à lire. Word numérote les en-têtes, et parfois le corps lui-même.
///
/// # Errors
///
/// [`DocumentError::Damaged`] si un nom de l'archive est illisible.
fn part_names(archive: &ZipArchive<Cursor<Vec<u8>>>) -> Result<Vec<String>, DocumentError> {
    let mut names = Vec::new();
    for name in archive.file_names() {
        let name = name.map_err(|_invalid| DocumentError::Damaged)?;
        if let Some(rank) = PARTS.iter().position(|start| is_part(&name, start)) {
            names.push((rank, name.into_owned()));
        }
    }
    names.sort();
    Ok(names.into_iter().map(|(_rank, name)| name).collect())
}

/// Dit si `name` est `start`, suivi ou non d'un numéro.
fn is_part(name: &str, start: &str) -> bool {
    name.strip_prefix(start)
        .and_then(|rest| rest.strip_suffix(".xml"))
        .is_some_and(|number| number.chars().all(|digit| digit.is_ascii_digit()))
}

/// XML de la partie `name`, dans la limite de `budget`, qui diminue d'autant.
fn part(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    name: &str,
    budget: &mut u64,
) -> Result<String, DocumentError> {
    let file = archive
        .by_name(name)
        .map_err(|_invalid| DocumentError::Damaged)?;
    let mut xml = Vec::new();
    // La taille annoncée par l'archive peut mentir : c'est la lecture qui est bornée.
    file.take(*budget + 1)
        .read_to_end(&mut xml)
        .map_err(|_invalid| DocumentError::Damaged)?;
    *budget = budget
        .checked_sub(xml.len() as u64)
        .ok_or(DocumentError::TooLarge)?;
    String::from_utf8(xml).map_err(|_other_encoding| DocumentError::Damaged)
}

/// Texte des parties lues jusqu'ici.
#[derive(Default)]
struct PartReader {
    text: String,
    /// Passages de texte ouverts, et si chacun est masqué. Une zone de texte en contient d'autres.
    runs: Vec<bool>,
    is_text: bool,
    table_depth: usize,
    /// Profondeur dans un élément de [`SKIPPED`].
    skipped_depth: usize,
}

impl PartReader {
    fn read(&mut self, xml: &str) -> Result<(), DocumentError> {
        *self = Self {
            text: std::mem::take(&mut self.text),
            ..Self::default()
        };
        let mut reader = Reader::from_str(xml);
        loop {
            match reader
                .read_event()
                .map_err(|_invalid| DocumentError::Damaged)?
            {
                Event::Start(tag) => self.open(&tag),
                Event::Empty(tag) => {
                    self.open(&tag);
                    self.close(tag.local_name().as_ref());
                }
                Event::End(tag) => self.close(tag.local_name().as_ref()),
                Event::Text(text) => self.push(&text.xml10_content()),
                Event::CData(text) => self.push(&text.xml10_content()),
                Event::GeneralRef(entity) => self.push_entity(&entity)?,
                Event::Eof => break,
                Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Comment(_) => {}
            }
            if self.text.len() > MAX_TEXT_BYTES {
                return Err(DocumentError::TooLarge);
            }
        }
        self.end_line();
        Ok(())
    }

    fn open(&mut self, tag: &BytesStart<'_>) {
        let name = tag.local_name();
        if self.skipped_depth > 0 || SKIPPED.contains(&name.as_ref()) {
            self.skipped_depth += 1;
            return;
        }
        match name.as_ref() {
            "r" => self.runs.push(false),
            "t" => self.is_text = true,
            "tbl" => self.table_depth += 1,
            "vanish" if is_on(tag) => {
                if let Some(is_hidden) = self.runs.last_mut() {
                    *is_hidden = true;
                }
            }
            "tab" if self.is_shown() => self.text.push('\t'),
            "br" | "cr" if self.is_shown() => self.text.push('\n'),
            "noBreakHyphen" if self.is_shown() => self.text.push('-'),
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        if self.skipped_depth > 0 {
            self.skipped_depth -= 1;
            return;
        }
        match name {
            "r" => {
                self.runs.pop();
            }
            "t" => self.is_text = false,
            // Une ligne de tableau reste sur une ligne de texte.
            "p" if self.table_depth > 0 => self.text.push(' '),
            "p" => self.text.push('\n'),
            "tc" => {
                self.text.truncate(self.text.trim_end_matches(' ').len());
                self.text.push('\t');
            }
            "tr" => {
                self.text.truncate(self.text.trim_end_matches('\t').len());
                self.text.push('\n');
            }
            "tbl" => self.table_depth = self.table_depth.saturating_sub(1),
            _ => {}
        }
    }

    fn is_shown(&self) -> bool {
        self.runs.last().is_some_and(|is_hidden| !is_hidden)
    }

    fn push(&mut self, text: &str) {
        if self.is_text && self.skipped_depth == 0 && self.is_shown() {
            self.text.push_str(text);
        }
    }

    /// Une entité que le XML ne définit pas d'office est refusée : elle pourrait gonfler sans fin.
    fn push_entity(&mut self, entity: &BytesRef<'_>) -> Result<(), DocumentError> {
        let character = entity
            .resolve_char_ref()
            .map_err(|_invalid| DocumentError::Damaged)?;
        if let Some(character) = character {
            self.push(character.encode_utf8(&mut [0; 4]));
            return Ok(());
        }
        let text = resolve_predefined_entity(entity).ok_or(DocumentError::Damaged)?;
        self.push(text);
        Ok(())
    }

    fn end_line(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
    }
}

/// Un réglage de Word vaut « oui » sauf mention contraire.
fn is_on(tag: &BytesStart<'_>) -> bool {
    !tag.attributes()
        .with_checks(false)
        .flatten()
        .any(|setting| {
            setting.key.local_name().as_ref() == "val"
                && matches!(&*setting.value, "0" | "false" | "off")
        })
}

#[cfg(test)]
mod tests;
