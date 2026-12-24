//! Types échangés avec l'interface (ADR-0014) : sérialisés en camelCase, sans texte interne.
//!
//! Aucun de ces types ne porte la clé d'API. Ceux qui citent du contenu (texte d'une réponse,
//! détail d'une confirmation) n'implémentent pas `Debug`.

mod apps;
mod backup;
mod day;
mod display_text;
mod error;
mod events;
mod folders;
mod history;
mod memories;
mod profile;
mod reminders;
mod routines;
mod usage;
mod voice;

pub use apps::ApplicationDto;
pub use backup::{BackupCopyDto, BackupPlace, BackupStatusDto};
pub use day::{DaySummaryDto, NextReminderDto};
#[cfg(test)]
pub(crate) use display_text::MAX_CONFIRMATION_TEXT_CHARS;
pub(crate) use display_text::{display_text, fits_confirmation};
pub use error::{IpcError, IpcErrorCode};
pub use events::{ClosedReason, RestartReasonDto, TurnEventDto};
pub use folders::AllowedFolderDto;
pub use history::HistoryEntryDto;
pub(crate) use memories::memory_list;
pub use memories::{MemoryDto, MemoryWriterDto, OutsideSourceDto};
pub use profile::{
    ActiveProfile, ApiKeyStatus, AutostartStatus, PinResetDto, ProfileSettings,
    ProfileSettingsInput, ProfileSummary, TurnOutcomeDto,
};
pub use reminders::{MissedReminderDto, MissedRemindersDto};
pub use routines::{PendingRoutine, RoutineDto, RoutineInput};
pub use usage::{BudgetStatusDto, MonthlyUsageDto};
pub use voice::{
    SpeechStatusDto, VoiceEventDto, VoiceStatusDto, VoiceStopReason, WakeStateDto, WakeStatusDto,
};

use nexus_core::Capability;

use crate::error::SessionError;

/// Nom d'une capacité dans le contrat IPC.
#[must_use]
pub const fn capability_name(capability: Capability) -> &'static str {
    match capability {
        Capability::Memory => "memory",
        Capability::Organization => "organization",
        Capability::Files => "files",
        Capability::Applications => "applications",
        Capability::Web => "web",
        Capability::Screen => "screen",
        Capability::Input => "input",
    }
}

/// Capacité nommée `name` dans le contrat IPC.
///
/// # Errors
///
/// [`SessionError::UnknownCapability`] si le nom n'existe pas.
pub fn capability_from_name(name: &str) -> Result<Capability, SessionError> {
    Capability::ALL
        .into_iter()
        .find(|capability| capability_name(*capability) == name)
        .ok_or(SessionError::UnknownCapability)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_back_every_capability_when_named() {
        // Arrange
        let names = Capability::ALL.map(capability_name);

        // Act
        let parsed: Vec<Capability> = names
            .iter()
            .map(|name| capability_from_name(name).expect("capacité connue"))
            .collect();

        // Assert
        assert_eq!(parsed, Capability::ALL);
    }

    #[test]
    fn should_reject_capability_when_name_unknown() {
        // Arrange
        let name = "teleportation";

        // Act
        let parsed = capability_from_name(name);

        // Assert
        assert!(matches!(parsed, Err(SessionError::UnknownCapability)));
    }
}
