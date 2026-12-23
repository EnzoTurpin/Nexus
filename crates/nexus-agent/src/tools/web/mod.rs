//! Outils du web (ADR-0019).

use nexus_storage::OutsideContent;

use super::Tool;

mod page;
#[cfg(test)]
mod page_tests;
mod search;
#[cfg(test)]
mod search_tests;

/// Vrai si la conversation a lu un fichier ou l'écran : les mots ou l'adresse envoyés pourraient en
/// porter un secret, l'utilisateur les voit d'abord (ADR-0019, D3 ; ADR-0022, D5).
const fn is_private(read: OutsideContent) -> bool {
    read.file || read.screen
}

/// Outils du web à enregistrer.
pub(super) fn web_tools() -> Vec<Box<dyn Tool>> {
    vec![Box::new(search::SearchWeb), Box::new(page::ReadWebPage)]
}
