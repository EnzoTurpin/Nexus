//! Agent de NEXUS : conversation avec l'API Claude, coûts et budget.
//!
//! L'agent enregistre chaque message tel qu'il est envoyé à l'API, avant et après chaque réponse,
//! et la consommation de chaque requête au tarif du modèle qui l'a servie.

mod agent;
mod betas;
mod budget;
mod client;
mod compaction;
#[cfg(test)]
mod compaction_live_tests;
#[cfg(test)]
mod compaction_tests;
mod configuration;
pub mod confirmation;
mod date_message;
mod error;
mod events;
mod history;
mod model;
mod pricing;
mod request;
mod settings;
mod store;
#[cfg(test)]
mod test_support;
mod tools;
mod transformations;
mod usage;

pub use agent::Agent;
pub use error::AgentError;
pub use events::{RestartReason, TurnEvent, TurnOutcome};
pub use secrecy::SecretString;
pub use settings::TurnSettings;
pub use tokio_util::sync::CancellationToken;
