//! Stockage local de NEXUS (ADR-0006, ADR-0013).
//!
//! Un registre commun des profils, `profiles.sqlite`, et une base SQLite par profil. L'API est
//! synchrone : l'appelant l'exécute hors du fil de l'interface (`spawn_blocking`). Les instants
//! sont fournis par l'appelant, qui lit son horloge injectée.

mod backup;
mod connection;
mod convert;
mod error;
mod fts;
mod installation;
mod paths;
mod pin_hash;
mod profile_store;
mod registry;
mod restore;
mod safety_copy;

pub use backup::{BACKUP_FOLDER_NAME, Backups};
pub use error::StorageError;
pub use installation::{Installation, installations_in};
pub use profile_store::{
    ActionOutcome, AllowedFolder, AppList, AuditEntry, AuditRecord, ChosenApp, Configuration,
    ConversationId, HistoryEntry, MAX_PENDING_REMINDERS, Memory, MemoryId, MemorySource,
    MemoryWriter, MessageKind, NewCompaction, NewMessage, Note, NoteId, OutsideContent,
    OutsideSource, ProfileStore, Reminder, ReminderDraft, ReminderId, ReminderState,
    RequestContext, Role, Routine, RoutineDraft, RoutineId, Seq, StoredMessage, Task, TaskDraft,
    TaskFilter, TaskId, UsageRecord, UserResponse,
};
pub use registry::{
    Alarm, AlarmState, PinCheck, PinReset, ProfileRegistry, SPEECH_VOICES, SpeechSettings,
    UnlockedProfile,
};
pub use safety_copy::remove_expired_copies;
