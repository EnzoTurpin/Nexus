//! Fichiers que NEXUS lit (ADR-0018, D4) : texte, PDF et Word, d'après l'extension, et jamais un fichier dont
//! le nom annonce des mots de passe ou des clés.

use std::path::Path;

use nexus_agent::{FileError, folded};
use nexus_documents::DocumentKind;

/// Façon de lire un fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Text,
    Document(DocumentKind),
}

/// Extensions lues. Toute autre est refusée : les coffres (`.kdbx`), les clés (`.pem`, `.key`) et
/// les fichiers sans extension (`id_rsa`) le sont donc d'office.
const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "text", "md", "markdown", "rst", "tex", "csv", "tsv", "log", "json", "xml", "yaml",
    "yml", "toml", "ini", "cfg", "conf", "srt", "vtt", "ics", "vcf", "html", "htm", "css", "js",
    "jsx", "ts", "tsx", "py", "rs", "java", "c", "h", "cpp", "hpp", "cs", "go", "php", "rb", "lua",
    "sql", "sh", "bat", "cmd", "ps1",
];

/// Extensions que NEXUS crée et modifie : du texte que Windows n'exécute pas. Ni script, ni page web,
/// ni code, ni réglage de programme.
const WRITABLE_EXTENSIONS: &[&str] = &[
    "txt", "text", "md", "markdown", "rst", "tex", "csv", "tsv", "log", "json", "xml", "yaml",
    "yml", "toml", "srt", "vtt", "ics", "vcf", "css",
];

/// Morceaux de nom, de dossier ou de fichier, qui annoncent un secret. Ils sont comparés sans
/// accent, sans casse, au singulier, et les signes de ponctuation y valent une espace. Une espace au
/// début ou à la fin exige un début ou une fin de mot ; une espace au milieu est facultative.
const SECRET_MARKS: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "mot de passe",
    "motdepasse",
    "motsdepasse",
    " mdp",
    "identifiant",
    "credential",
    " token ",
    " pwd ",
    "access key",
    "client secret",
    "cle privee",
    "clesprivee",
    "private key",
    "cle api",
    "api key",
    "apikey",
    "code pin ",
    "code de secour",
    "codesdesecour",
    "code de recuperation",
    "cle de recuperation",
    "phrase de recuperation",
    "recovery code",
    "recovery key",
    "recovery phrase",
    "backup code",
    "seed phrase",
    "bitlocker",
    "bitwarden",
    "keepass",
    "lastpass",
    "dashlane",
    "nordpas",
    "proton pas",
    " id rsa",
    " id ed25519",
    " id ecdsa",
];

/// Noms qui n'annoncent un secret que seuls ou au bout d'un nom composé (`app-secrets.yaml`) : « Le
/// secret de la licorne.txt » se lit.
const SECRET_NAMES: &[&str] = &["secret", "secrets"];

/// Extensions des coffres de mots de passe et des clés.
const SECRET_EXTENSIONS: &[&str] = &[
    "kdbx",
    "kdb",
    "pem",
    "key",
    "pfx",
    "p12",
    "ppk",
    "jks",
    "keystore",
    "asc",
    "gpg",
    "wallet",
    "opvault",
    "1pif",
    "1pux",
    "agilekeychain",
];

/// Fichiers et dossiers de clés ou de réglages sensibles, données des applications et sauvegardes
/// de tous les profils ([`nexus_storage::BACKUP_FOLDER_NAME`]).
const SECRET_ITEMS: &[&str] = &[
    ".env",
    ".ssh",
    ".aws",
    ".gnupg",
    ".netrc",
    ".npmrc",
    "appdata",
    "sauvegardes nexus",
];

/// Façon de lire le fichier `path`, d'après son chemin résolu.
///
/// # Errors
///
/// [`FileError::Secret`] ou [`FileError::NotText`].
pub(super) fn format(path: &str) -> Result<Format, FileError> {
    check_name(path)?;
    if has_extension(path, TEXT_EXTENSIONS) {
        Ok(Format::Text)
    } else if has_extension(path, &["pdf"]) {
        Ok(Format::Document(DocumentKind::Pdf))
    } else if has_extension(path, &["docx"]) {
        Ok(Format::Document(DocumentKind::Word))
    } else {
        Err(FileError::NotText)
    }
}

/// Dit si NEXUS peut créer ou modifier le fichier `path`, d'après son chemin.
///
/// # Errors
///
/// [`FileError::Secret`] ou [`FileError::NotWritable`].
pub(super) fn check_writable(path: &str) -> Result<(), FileError> {
    check_name(path)?;
    if has_extension(path, WRITABLE_EXTENSIONS) {
        Ok(())
    } else {
        Err(FileError::NotWritable)
    }
}

/// Refuse un chemin dont un nom annonce des mots de passe ou des clés.
///
/// # Errors
///
/// [`FileError::Secret`].
pub(super) fn check_name(path: &str) -> Result<(), FileError> {
    if path.split('\\').any(is_secret) {
        return Err(FileError::Secret);
    }
    Ok(())
}

/// Refuse un chemin qui ne se déplace pas et ne se jette pas : mots de passe, clés et coffres.
///
/// # Errors
///
/// [`FileError::Secret`].
pub(super) fn check_movable(path: &str) -> Result<(), FileError> {
    let is_known = |name: &str| {
        let name = name.to_lowercase();
        SECRET_ITEMS.contains(&name.as_str()) || name.starts_with(".env.")
    };
    if has_extension(path, SECRET_EXTENSIONS) || path.split('\\').any(is_known) {
        return Err(FileError::Secret);
    }
    check_name(path)
}

fn has_extension(path: &str, extensions: &[&str]) -> bool {
    let extension = Path::new(path).extension().and_then(|text| text.to_str());
    extension.is_some_and(|text| extensions.contains(&text.to_lowercase().as_str()))
}

fn is_secret(name: &str) -> bool {
    let name = folded(name);
    let stem = name.split('.').next().unwrap_or(&name).trim();
    let words: Vec<&str> = name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.strip_suffix('s').unwrap_or(word))
        .collect();
    let spaced = format!(" {} ", words.join(" "));
    let joined = words.concat();
    let ends_as_secret = stem
        .rsplit(['-', '_'])
        .next()
        .is_some_and(|last| SECRET_NAMES.contains(&last));
    ends_as_secret
        || SECRET_MARKS.iter().any(|mark| {
            let is_compound = mark.trim().contains(' ');
            spaced.contains(mark) || (is_compound && joined.contains(&mark.replace(' ', "")))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused_as_secret(names: &[&str]) -> Vec<bool> {
        names
            .iter()
            .map(|name| format(&format!(r"C:\Users\a\Documents\{name}")) == Err(FileError::Secret))
            .collect()
    }

    #[test]
    fn should_refuse_file_when_name_announces_a_secret() {
        // Arrange
        let names = [
            "Mots de passe Google Chrome.csv",
            "Mes_Mots-de-Passe.txt",
            "MDP.txt",
            "Chrome Passwords.csv",
            "client_secret_123.json",
            "secrets.yaml",
            "bitwarden_export_2026.csv",
            "codes de secours.txt",
            "Clé privée.txt",
            "id_rsa.txt",
            "Clés API.txt",
            "Cle\u{301}s de récupération.txt",
            "Phrases de récupération.txt",
            "codes de récupération.txt",
            "identifiants.txt",
            "github_token.txt",
            "PrivateKey.txt",
            "clientSecret.json",
            "CodesDeSecours.txt",
            "my-secrets.yaml",
            "accessKeys.csv",
            "Proton Pass_export.csv",
        ];

        // Act
        let refused = refused_as_secret(&names);

        // Assert
        assert_eq!(refused, [true; 22]);
    }

    #[test]
    fn should_refuse_file_when_its_folder_announces_a_secret() {
        // Arrange
        let path = r"C:\Users\a\Documents\Mots de passe\banque.txt";

        // Act
        let checked = format(path);

        // Assert
        assert_eq!(checked, Err(FileError::Secret));
    }

    #[test]
    fn should_accept_file_when_name_only_looks_like_a_secret() {
        // Arrange
        let names = [
            "Le secret de la licorne.txt",
            "cmdparser.py",
            "tokenizer.rs",
        ];

        // Act
        let checked = names.map(|name| format(&format!(r"C:\Users\a\Documents\{name}")));

        // Assert
        assert_eq!(checked, [Ok(Format::Text); 3]);
    }

    #[test]
    fn should_refuse_file_when_extension_is_not_text() {
        // Arrange
        let names = [
            "a.doc",
            "a.docm",
            "a.kdbx",
            "a.pem",
            "a.exe",
            "sans-extension",
        ];

        // Act
        let checked = names.map(|name| format(&format!(r"C:\Users\a\Documents\{name}")));

        // Assert
        assert_eq!(checked, [Err(FileError::NotText); 6]);
    }

    #[test]
    fn should_read_as_document_when_file_is_pdf_or_word() {
        // Arrange
        let names = ["Facture.PDF", "Lettre.docx"];

        // Act
        let formats = names.map(|name| format(&format!(r"C:\Users\a\Documents\{name}")));

        // Assert
        let expected = [DocumentKind::Pdf, DocumentKind::Word];
        assert_eq!(formats, expected.map(|kind| Ok(Format::Document(kind))));
    }

    #[test]
    fn should_accept_file_when_extension_is_uppercase() {
        // Arrange
        let path = r"C:\Users\a\Documents\LISEZMOI.TXT";

        // Act
        let checked = format(path);

        // Assert
        assert_eq!(checked, Ok(Format::Text));
    }
}
