//! Voix de NEXUS sur le PC (ADR-0020) : capture du micro, reconnaissance de la parole, lecture à
//! voix haute et téléchargement vérifié des modèles.
//!
//! Aucun son ne s'écrit sur le disque ni ne quitte le PC, et aucun texte reconnu n'est journalisé.

mod call;
mod error;
mod loudspeaker;
mod microphone;
mod models;
mod reader;
mod recognizer;
mod segments;
mod sound;
mod speech;
mod synthesizer;
mod watcher;

pub use call::Call;
pub use error::VoiceError;
pub use microphone::Microphone;
pub use models::{ModelFile, ModelStore};
pub use reader::Reader;
pub use recognizer::Recognizer;
pub use sound::{MAX_SECONDS, Sound};
pub use synthesizer::Synthesizer;
pub use watcher::Watcher;
