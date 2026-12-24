//! Session du profil actif de NEXUS (ADR-0014) : profils, PIN, réglages, tours, confirmations et
//! clé d'API, et les types échangés avec l'interface.
//!
//! Ce crate ne dépend pas de Tauri : `src-tauri` n'en garde que la liaison, et toute la logique
//! sensible reste testée ici.

mod alarms;
mod api_key;
mod app_filter;
mod apps;
mod autostart;
mod backups;
mod broker;
mod control_filter;
mod core;
mod day;
mod error;
mod files;
mod folder_filter;
mod folders;
mod history;
pub mod ipc;
mod links;
mod listening;
mod memories;
#[cfg(test)]
mod memories_tests;
mod missed;
mod notice;
mod old_copies;
mod pilot;
mod profiles;
mod refused_sites;
mod reminder_audit;
mod restores;
mod routines;
#[cfg(test)]
mod routines_tests;
mod scheduler;
mod speech;
mod turn;
mod usage;
mod vault;
mod voice;
mod waking;

#[cfg(test)]
mod api_key_tests;
#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod autostart_tests;
#[cfg(test)]
mod backups_tests;
#[cfg(test)]
mod day_tests;
#[cfg(test)]
mod folders_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod links_tests;
#[cfg(test)]
mod missed_tests;
#[cfg(test)]
mod profiles_tests;
#[cfg(test)]
mod scheduler_tests;
#[cfg(test)]
mod speech_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod usage_tests;
#[cfg(test)]
mod voice_fakes;
#[cfg(test)]
mod voice_tests;
#[cfg(test)]
mod waking_tests;

pub use apps::{AppCatalog, AppCatalogError, AppSource, InstalledApp, app_launcher};
pub use autostart::{Autostart, AutostartError};
pub use broker::{CONFIRMATION_TTL, EventSink};
pub use control_filter::is_controllable;
pub use core::{AgentFactory, AppCore};
pub use error::SessionError;
pub use files::{DiskSystem, DocumentReader, OpenedPath, file_library};
pub use folders::{FolderSystem, FolderSystemError};
pub use history::{HISTORY_ENTRY_MAX_CHARS, HISTORY_LIMIT};
pub use links::{LinkError, LinkOpener};
pub use missed::MISSED_LIMIT;
pub use nexus_agent::{
    BrowserPart, CallReason, CancellationToken, CaptureError, Computer, ControlKey, FileError,
    KeyPress, LaunchError, MouseButton, PictureArea, PicturePoint, PilotError, PilotedWindow,
    ScreenCapturer, Screenshot, Target, TargetKind, WindowAct, fitted_size,
};
pub use nexus_documents::DocumentKind;
pub use notice::{Notice, NoticeSubject, NoticeTag, Notifier, NotifyError};
pub use pilot::{WindowDesk, window_pilot};
pub use scheduler::{LATE_AFTER, MAX_SLEEP, MIN_SLEEP};
pub use speech::{Speaking, SpeechEnd};
pub use turn::MAX_MESSAGE_CHARS;
pub use vault::KeyVault;
pub use voice::{Listening, VoiceEngine, VoiceError, VoiceSink};
pub use waking::{WakeCall, WakeEnd, Waking};
