//! Noms donnés à un nouveau fichier ou dossier (ADR-0018, D5).

use crate::folder_filter::has_plain_name;

/// Longueur maximale d'un nom, en unités UTF-16 : la limite de Windows est 255.
const MAX_NAME_UNITS: usize = 200;

/// Noms que Windows réserve à des périphériques, même suivis d'une extension.
const DEVICES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];

/// Fichiers que Windows interprète de lui-même.
const INTERPRETED: &[&str] = &["desktop.ini", "autorun.inf", "folder.htt"];

/// Fichiers dont un outil de développement exécute ou suit le contenu.
const EXECUTED: &[&str] = &[
    "package.json",
    "composer.json",
    "cargo.toml",
    "pyproject.toml",
    "docker-compose.yml",
    "docker-compose.yaml",
    "compose.yml",
    "compose.yaml",
    "tasks.json",
    "launch.json",
    "settings.json",
    "pom.xml",
    "build.xml",
    "claude.md",
    "agents.md",
];

/// Dit si un fichier nommé `name` peut faire agir un outil de développement.
pub(super) fn is_executed(name: &str) -> bool {
    EXECUTED.contains(&name.to_lowercase().as_str())
}

/// Dit si `name` peut nommer un nouvel élément. Un nom en `.{…}` ferait d'un dossier un raccourci
/// vers un élément de Windows.
pub(super) fn is_new_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower.split('.').next().unwrap_or(&lower).trim_end();
    has_plain_name(name)
        && !name.starts_with(' ')
        && !name.contains(['<', '>', '"', '|', '?', '*'])
        && !name.contains(".{")
        && name.encode_utf16().count() <= MAX_NAME_UNITS
        && !DEVICES.contains(&stem)
        && !is_numbered_port(stem)
        && !INTERPRETED.contains(&lower.as_str())
}

/// `COM1` à `COM9` et `LPT1` à `LPT9`, exposants compris.
fn is_numbered_port(stem: &str) -> bool {
    let number = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    number.is_some_and(|number| {
        let mut characters = number.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_digit() || matches!(first, '¹' | '²' | '³'))
            && characters.next().is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_accept_name_when_ordinary() {
        // Arrange
        let names = [
            "Factures 2026",
            "Été.txt",
            "communes.csv",
            "a.b.md",
            "com10",
        ];

        // Act
        let accepted = names.map(is_new_name);

        // Assert
        assert_eq!(accepted, [true; 5]);
    }

    #[test]
    fn should_refuse_name_when_windows_would_interpret_it() {
        // Arrange
        let names = [
            "con",
            "NUL.txt",
            "com1.txt",
            "LPT²",
            "a:b.txt",
            "a?.txt",
            "a. ",
            " a",
            ".env",
            "..",
            "",
            "Dossier.{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
            "Desktop.ini",
            "a/b",
        ];

        // Act
        let accepted = names.map(is_new_name);

        // Assert
        assert_eq!(accepted, [false; 14]);
    }

    #[test]
    fn should_refuse_name_when_too_long() {
        // Arrange
        let name = "a".repeat(MAX_NAME_UNITS + 1);

        // Act
        let accepted = is_new_name(&name);

        // Assert
        assert!(!accepted);
    }
}
