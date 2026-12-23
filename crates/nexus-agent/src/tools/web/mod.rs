//! Outils du web (ADR-0019).

use super::{Tool, ToolError};
use crate::error::AgentError;

mod page;
#[cfg(test)]
mod page_tests;
mod search;
#[cfg(test)]
mod search_tests;

const NO_BUDGET: &str = "Le budget du mois est épuisé : rien n'a été envoyé.";

/// Erreur d'outil pour une requête web qui n'a pas abouti.
fn sending_error(error: AgentError) -> ToolError {
    match error {
        AgentError::BudgetExhausted => ToolError::Refused(NO_BUDGET),
        other => ToolError::Failed(other),
    }
}

/// Outils du web à enregistrer.
pub(super) fn web_tools() -> Vec<Box<dyn Tool>> {
    vec![Box::new(search::SearchWeb), Box::new(page::ReadWebPage)]
}
