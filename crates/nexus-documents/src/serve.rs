//! Travail du processus de lecture.

use std::io::{Read, Write};
use std::thread;

use crate::{DocumentKind, convert};

/// Windows ne donne qu'un mégaoctet au fil principal : un PDF honnête mais très imbriqué le
/// dépasserait.
const STACK_BYTES: usize = 16 * 1024 * 1024;

/// Code de fin quand la bibliothèque s'est arrêtée par une panique, ou que Windows a refusé le fil. Il
/// ne correspond à aucune [`crate::DocumentError`] : NEXUS le journalise comme un plantage.
const CRASHED: u8 = 20;

/// Convertit le document lu dans `input` et rend le code de fin du processus : 0 si tout le texte
/// est écrit dans `output`, sinon
/// [`crate::DocumentError::code`] ou un code inconnu après un plantage.
pub fn serve(
    kind: DocumentKind,
    input: impl Read + Send + 'static,
    output: impl Write + Send + 'static,
) -> u8 {
    let converted = thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || convert(kind, input, output))
        .map(thread::JoinHandle::join);
    match converted {
        Ok(Ok(Ok(()))) => 0,
        Ok(Ok(Err(error))) => error.code(),
        Ok(Err(_)) | Err(_) => CRASHED,
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor};
    use std::sync::mpsc::{Sender, channel};

    use super::*;
    use crate::DocumentError;
    use crate::pdf::tests::pdf_with;

    struct Sent(Sender<Vec<u8>>);

    impl Write for Sent {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.send(bytes.to_vec()).map_err(io::Error::other)?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Panics;

    impl Read for Panics {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            panic!("essai")
        }
    }

    #[test]
    fn should_write_text_and_end_with_zero_when_document_is_readable() {
        // Arrange
        let (sender, receiver) = channel();
        let document = Cursor::new(pdf_with("BT /F 12 Tf 50 700 Td (Bonjour) Tj ET"));

        // Act
        let code = serve(DocumentKind::Pdf, document, Sent(sender));

        // Assert
        let written: Vec<u8> = receiver.iter().flatten().collect();
        assert_eq!(
            (code, written.as_slice()),
            (0, "[Page 1]\nBonjour\n".as_bytes())
        );
    }

    #[test]
    fn should_end_with_error_code_when_document_is_damaged() {
        // Arrange
        let document = Cursor::new(b"pas un document".to_vec());

        // Act
        let code = serve(DocumentKind::Word, document, io::sink());

        // Assert
        assert_eq!(code, DocumentError::Damaged.code());
    }

    #[test]
    fn should_end_with_unknown_code_when_reading_panics() {
        // Act
        let code = serve(DocumentKind::Pdf, Panics, io::sink());

        // Assert
        assert_eq!(
            (code, DocumentError::from_code(i32::from(code))),
            (CRASHED, None)
        );
    }

    #[test]
    fn should_find_error_again_when_given_its_code() {
        // Arrange
        let errors = [
            DocumentError::Protected,
            DocumentError::NoText,
            DocumentError::TooLarge,
            DocumentError::Damaged,
        ];

        // Act
        let found = errors.map(|error| DocumentError::from_code(i32::from(error.code())));

        // Assert
        assert_eq!(found, errors.map(Some));
    }

    #[test]
    fn should_find_kind_again_when_given_its_name() {
        // Arrange
        let kinds = [DocumentKind::Pdf, DocumentKind::Word];

        // Act
        let found = kinds.map(|kind| DocumentKind::from_name(kind.name()));

        // Assert
        assert_eq!(found, kinds.map(Some));
    }
}
