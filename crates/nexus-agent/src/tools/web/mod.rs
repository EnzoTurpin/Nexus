//! Outils du web (ADR-0019).

use super::Tool;

mod search;
#[cfg(test)]
mod search_tests;

/// Outils du web à enregistrer.
pub(super) fn web_tools() -> Vec<Box<dyn Tool>> {
    vec![Box::new(search::SearchWeb)]
}
