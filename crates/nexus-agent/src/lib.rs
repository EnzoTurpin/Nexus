//! Agent de NEXUS : conversation avec l'API Claude, coûts et budget.
//!
//! L'agent enregistre chaque message tel qu'il est envoyé à l'API, avant et après chaque réponse,
//! et la consommation de chaque requête au tarif du modèle qui l'a servie.

mod agent;
mod applications;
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
pub mod control;
mod date_message;
mod error;
mod events;
mod files;
mod history;
mod model;
mod plan;
mod pricing;
mod request;
mod screen;
mod settings;
mod side;
mod store;
#[cfg(test)]
mod test_support;
mod tools;
mod transformations;
mod usage;
mod web;

pub use agent::{Agent, RoutineRequest};
pub use applications::{AppLauncher, LaunchError, NoApplications, OpenableApp};
pub use control::{
    BrowserPart, CallReason, ControlKey, KeyPress, MouseButton, NoWindows, PictureArea,
    PicturePoint, PilotError, PilotedWindow, Target, TargetKind, WindowAct, WindowPilot, site_name,
};
pub use error::AgentError;
pub use events::{RestartReason, TurnEvent, TurnOutcome};
pub use files::{
    CheckedChange, Computer, FileChange, FileEntry, FileError, FileLibrary, FilePlace, FileStamp,
    FolderContent, FoundFiles, FoundPlace,
};
pub use plan::{PlanStep, StepStatus};
pub use screen::{CaptureError, NoScreen, ScreenCapturer, Screenshot, fitted_size};
pub use secrecy::SecretString;
pub use settings::TurnSettings;
pub use tokio_util::sync::CancellationToken;
pub use tools::registry::tooled_capabilities;
pub use tools::text::folded;

/// Faux serveur de l'API et réponse type, pour les tests des crates qui pilotent l'agent.
#[cfg(feature = "test-util")]
pub mod test_util {
    pub use anthropic::ErrorType;
    pub use anthropic::transport::mock::MockHttpClient;
    pub use anthropic::types::beta::messages::BetaMessage;
}
