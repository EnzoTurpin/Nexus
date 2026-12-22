//! Confirmation d'une action par l'utilisateur (ADR-0009).
//!
//! L'agent ne sait pas comment l'interface pose la question : il reçoit un [`Confirmer`] et
//! attend sa réponse. L'arrêt d'urgence annule l'attente.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use nexus_core::{Capability, RiskLevel};

/// Réponse attendue d'un [`Confirmer`].
pub type ConfirmFuture<'a> = Pin<Box<dyn Future<Output = ConfirmationAnswer> + Send + 'a>>;

/// Demande à l'utilisateur s'il autorise une action.
pub trait Confirmer: Send + Sync {
    /// Pose la question décrite par `request` et rend la réponse de l'utilisateur.
    fn confirm<'a>(&'a self, request: &'a ConfirmationRequest) -> ConfirmFuture<'a>;
}

/// Ce qu'un appel montre à l'utilisateur avant de s'exécuter : l'interface traduit l'action
/// en titre et affiche le détail en dessous.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmationText {
    /// Clé i18n de l'action, fixe pour un outil (`tools.memory.remember`) : le texte affiché
    /// vient des fichiers de traduction de l'interface.
    pub action: &'static str,
    /// Données concernées, citées telles quelles.
    pub detail: String,
    /// Où l'action a lieu, quand `detail` est un texte ou une destination : l'interface l'affiche à
    /// part, pour qu'un texte ne puisse pas se faire passer pour un chemin.
    pub place: Option<String>,
    /// Texte remplacé par l'action, s'il y en a un : l'interface l'affiche à part, pour qu'un
    /// nouveau texte ne puisse pas se faire passer pour l'ancien.
    pub replaced: Option<String>,
}

/// Action soumise à l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmationRequest {
    /// Nom de l'outil, tiré du registre.
    pub tool: &'static str,
    pub capability: Capability,
    pub risk: RiskLevel,
    /// Ce que l'action fera et les données concernées.
    pub text: ConfirmationText,
}

impl fmt::Debug for ConfirmationText {
    // Le détail cite des données personnelles : il ne doit pas finir dans un journal.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmationText")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ConfirmationRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmationRequest")
            .field("tool", &self.tool)
            .field("capability", &self.capability)
            .field("risk", &self.risk)
            .field("text", &self.text)
            .finish()
    }
}

/// Réponse de l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmationAnswer {
    Approved,
    Rejected,
}

/// Caractères de format (catégorie Unicode Cf) refusés : marques bidirectionnelles, espaces de
/// largeur nulle, caractères de troncature et d'étiquette. L'assembleur de largeur nulle
/// (U+200D), qui compose les emoji, reste permis : il ne déplace ni ne cache aucun texte.
const FORBIDDEN_FORMAT: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{0600}', '\u{0605}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{06DD}', '\u{06DD}'),
    ('\u{070F}', '\u{070F}'),
    ('\u{0890}', '\u{0891}'),
    ('\u{08E2}', '\u{08E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200C}'),
    ('\u{200E}', '\u{200F}'),
    ('\u{2028}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// Autres caractères invisibles refusés : liant de graphèmes, voyelles khmères muettes,
/// sélecteurs mongols, remplissages Hangul et braille vide, qui s'affichent en blanc, et
/// sélecteurs de variante, sauf U+FE0E et U+FE0F qui choisissent l'aspect d'un emoji. Une suite
/// de sélecteurs pourrait cacher des octets derrière un emoji.
const FORBIDDEN_INVISIBLE: &[(char, char)] = &[
    ('\u{034F}', '\u{034F}'),
    ('\u{17B4}', '\u{17B5}'),
    ('\u{180B}', '\u{180D}'),
    ('\u{180F}', '\u{180F}'),
    ('\u{115F}', '\u{1160}'),
    ('\u{2800}', '\u{2800}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{FE00}', '\u{FE0D}'),
    ('\u{FFA0}', '\u{FFA0}'),
    ('\u{E0100}', '\u{E01EF}'),
];

/// Caractère qui ne s'affiche pas, ou qui change l'ordre d'affichage du texte qui l'entoure :
/// refusé dans un texte soumis à confirmation. Les caractères de contrôle sont à part.
#[must_use]
pub fn is_hidden_character(character: char) -> bool {
    FORBIDDEN_FORMAT
        .iter()
        .chain(FORBIDDEN_INVISIBLE)
        .any(|&(first, last)| (first..=last).contains(&character))
}

/// Sélecteur de variante d'un emoji (texte ou image). Un emoji n'en prend qu'un : deux à la
/// suite ne servent qu'à cacher des octets.
#[must_use]
pub const fn is_variation_selector(character: char) -> bool {
    matches!(character, '\u{FE0E}' | '\u{FE0F}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_detail_when_confirmation_request_debug_printed() {
        // Arrange
        let request = ConfirmationRequest {
            tool: "forget_memory",
            capability: Capability::Memory,
            risk: RiskLevel::Sensitive,
            text: ConfirmationText {
                action: "tools.memory.forget",
                detail: "Code du portail : 1234".to_owned(),
                place: None,
                replaced: None,
            },
        };

        // Act
        let printed = format!("{request:?}");

        // Assert
        assert!(!printed.contains("1234"));
        assert!(printed.contains("tools.memory.forget"));
    }
}
