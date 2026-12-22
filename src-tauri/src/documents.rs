//! Lecture des PDF et des documents Word dans un processus à part (ADR-0018, D10) : NEXUS se
//! relance lui-même, sans fenêtre, avec une mémoire et une durée bornées.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use nexus_documents::{DocumentError, DocumentKind, MAX_TEXT_BYTES, serve};
use nexus_session::{CancellationToken, DocumentReader, FileError};
use nexus_windows::{ConfinedError, Finished, Limits, run_confined};

/// Premier argument du processus de lecture, suivi du format.
const READ_DOCUMENT: &str = "--read-document";

const LIMITS: Limits = Limits {
    memory_bytes: 512 * 1024 * 1024,
    duration: Duration::from_secs(10),
    output_bytes: MAX_TEXT_BYTES as u64,
};

/// Travail du processus de lecture, si `args` (nom du programme compris) le demande : lit le
/// document sur l'entrée, écrit son texte sur la sortie et rend le code de fin.
pub fn read_document(args: impl IntoIterator<Item = String>) -> Option<u8> {
    let mut args = args.into_iter().skip(1);
    if args.next().as_deref() != Some(READ_DOCUMENT) {
        return None;
    }
    // Format inconnu : le processus finit quand même ici, sans ouvrir une seconde fenêtre.
    let code = args
        .next()
        .as_deref()
        .and_then(DocumentKind::from_name)
        .map_or(DocumentError::Damaged.code(), |kind| {
            serve(kind, io::stdin(), io::stdout())
        });
    Some(code)
}

/// Lecteur qui lance le programme de NEXUS pour chaque document.
pub struct IsolatedReader {
    program: PathBuf,
}

impl IsolatedReader {
    /// Lecteur qui lance `program`, un exécutable de NEXUS.
    #[must_use]
    pub const fn new(program: PathBuf) -> Self {
        Self { program }
    }

    /// Lecteur qui relance le programme en cours.
    ///
    /// # Errors
    ///
    /// L'erreur de Windows si l'emplacement du programme est inconnu.
    pub(crate) fn installed() -> io::Result<Self> {
        std::env::current_exe().map(Self::new)
    }
}

impl DocumentReader for IsolatedReader {
    fn text(
        &self,
        kind: DocumentKind,
        document: Vec<u8>,
        cancel: &CancellationToken,
    ) -> Result<String, FileError> {
        let args = [OsStr::new(READ_DOCUMENT), OsStr::new(kind.name())];
        let finished = run_confined(&self.program, &args, document, LIMITS, || {
            cancel.is_cancelled()
        })
        .map_err(|error| confined_error(&error))?;
        text_of(finished)
    }
}

fn text_of(finished: Finished) -> Result<String, FileError> {
    if finished.code == Some(0) {
        return String::from_utf8(finished.output).map_err(|_invalid| FileError::Unreadable);
    }
    match finished.code.and_then(DocumentError::from_code) {
        Some(DocumentError::Protected) => Err(FileError::Protected),
        Some(DocumentError::NoText) => Err(FileError::NoText),
        Some(DocumentError::TooLarge) => Err(FileError::TooLarge),
        Some(DocumentError::Damaged) => Err(FileError::Unreadable),
        None => {
            tracing::warn!(code = finished.code, "le lecteur de documents a planté");
            Err(FileError::Unreadable)
        }
    }
}

fn confined_error(error: &ConfinedError) -> FileError {
    tracing::warn!(%error, "lecture d'un document arrêtée");
    match error {
        ConfinedError::TimedOut => FileError::Unreadable,
        ConfinedError::Cancelled => FileError::Cancelled,
        ConfinedError::TooMuchOutput => FileError::TooLarge,
        ConfinedError::System(_) => FileError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finished(code: i32, output: &[u8]) -> Finished {
        Finished {
            code: Some(code),
            output: output.to_vec(),
        }
    }

    #[test]
    fn should_not_read_document_when_nexus_starts_normally() {
        // Arrange
        let args = ["nexus.exe", "--hidden"].map(str::to_owned);

        // Act
        let code = read_document(args);

        // Assert
        assert_eq!(code, None);
    }

    #[test]
    fn should_end_with_error_when_format_is_unknown() {
        // Arrange
        let args = ["nexus.exe", READ_DOCUMENT, "tableur"].map(str::to_owned);

        // Act
        let code = read_document(args);

        // Assert
        assert_eq!(code, Some(DocumentError::Damaged.code()));
    }

    #[test]
    fn should_report_unreadable_when_reader_crashed() {
        // Act
        let text = text_of(finished(101, b"d\xC3\xA9but"));

        // Assert
        assert_eq!(text, Err(FileError::Unreadable));
    }

    #[test]
    fn should_report_protection_when_reader_says_so() {
        // Act
        let text = text_of(finished(i32::from(DocumentError::Protected.code()), b""));

        // Assert
        assert_eq!(text, Err(FileError::Protected));
    }

    #[test]
    fn should_tell_reasons_apart_when_reading_was_stopped() {
        // Arrange
        let errors = [
            ConfinedError::TimedOut,
            ConfinedError::Cancelled,
            ConfinedError::TooMuchOutput,
            ConfinedError::System(io::Error::from(io::ErrorKind::NotFound)),
        ];

        // Act
        let told = errors.map(|error| confined_error(&error));

        // Assert
        let expected = [
            FileError::Unreadable,
            FileError::Cancelled,
            FileError::TooLarge,
            FileError::Unavailable,
        ];
        assert_eq!(told, expected);
    }
}
