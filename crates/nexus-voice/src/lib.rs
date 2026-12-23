//! Voix de NEXUS sur le PC (ADR-0020) : capture du micro, reconnaissance de la parole et
//! téléchargement vérifié des modèles.
//!
//! Aucun son ne s'écrit sur le disque ni ne quitte le PC, et aucun texte reconnu n'est journalisé.

mod error;
mod microphone;
mod models;
mod recognizer;
mod sound;

pub use error::VoiceError;
pub use microphone::Microphone;
pub use models::{ModelFile, ModelStore};
pub use recognizer::Recognizer;
pub use sound::{MAX_SECONDS, Sound};
