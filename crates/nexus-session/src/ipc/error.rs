//! Erreur renvoyée à l'interface : un code stable, jamais le texte d'une erreur interne.

use nexus_agent::AgentError;
use nexus_storage::StorageError;
use serde::Serialize;

use crate::error::SessionError;
use crate::voice::VoiceError;

/// Code d'erreur du contrat IPC ; le message affiché vient de `src/i18n/fr.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IpcErrorCode {
    NoActiveProfile,
    TurnInProgress,
    EmptyMessage,
    MessageTooLong,
    PinRejected,
    PinLocked,
    InvalidPinFormat,
    CannotResetOwnPin,
    /// L'autre profil n'a pas de PIN : rien à réinitialiser.
    NoPinToReset,
    InvalidProfileId,
    InvalidDisplayName,
    UnknownCapability,
    /// La capacité n'a pas encore d'outil : elle ne se consent pas.
    UnavailableCapability,
    UnknownAutonomy,
    /// Budget mensuel hors de 0,01 $ à 99 999,99 $.
    InvalidBudget,
    ProfileNotFound,
    ProfileAlreadyExists,
    DisplayNameTaken,
    DataTooNew,
    ApiKeyMissing,
    InvalidApiKeyFormat,
    /// Un profil est ouvert : la clé ne se règle qu'à l'écran des profils.
    ProfileOpen,
    ConfirmationUnknown,
    BudgetExhausted,
    InvalidApiKey,
    CreditExhausted,
    RateLimited,
    Overloaded,
    Network,
    Timeout,
    ApiError,
    KeyringUnavailable,
    AutostartUnavailable,
    UnknownApplication,
    InvalidSite,
    /// Demande, jours, heure ou plafond hors des bornes.
    InvalidMemory,
    MemoryNotFound,
    MemoryChanged,
    InvalidRoutine,
    TooManyRoutines,
    /// Routine déjà exécutée, écartée ou suspendue.
    RoutineNotDue,
    RoutineNotFound,
    ApplicationsUnavailable,
    FolderRefused,
    /// Dossier de Windows, de NEXUS ou du réseau, choisi pour les sauvegardes.
    BackupFolderRefused,
    /// Aucune copie du profil ce jour-là, ou disque débranché.
    BackupMissing,
    /// La copie choisie ne se relit pas.
    BackupDamaged,
    /// La base d'un profil déjà sauvegardé a disparu du disque.
    ProfileDataMissing,
    FolderAlreadyAllowed,
    FolderChoiceExpired,
    TooManyFolders,
    FolderUnavailable,
    /// L'adresse ne vient pas d'une recherche de la conversation.
    UnknownLink,
    LinkUnavailable,
    /// Le profil n'a pas activé la voix.
    VoiceDisabled,
    /// Les modèles de voix sont absents ou modifiés : il faut les télécharger.
    VoiceNotInstalled,
    /// Aucun micro utilisable.
    MicrophoneUnavailable,
    /// Windows refuse le micro à NEXUS.
    MicrophoneDenied,
    /// La parole n'a pas pu être reconnue.
    SpeechUnavailable,
    /// Aucune sortie de son utilisable.
    LoudspeakerUnavailable,
    /// La réponse n'a pas pu être lue à voix haute.
    ReadingFailed,
    /// Les modèles de voix ne se sont pas téléchargés.
    VoiceDownloadFailed,
    /// Les modèles de voix n'ont pas pu être enregistrés.
    VoiceDiskFailed,
    Storage,
    Internal,
}

/// Erreur d'une commande, telle que l'interface la reçoit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: IpcErrorCode,
    /// Secondes avant un nouvel essai du PIN, pour [`IpcErrorCode::PinLocked`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
    /// Code HTTP renvoyé par l'API, pour [`IpcErrorCode::ApiError`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
}

impl IpcError {
    const fn code(code: IpcErrorCode) -> Self {
        Self {
            code,
            retry_after_seconds: None,
            status: None,
        }
    }
}

impl From<SessionError> for IpcError {
    fn from(error: SessionError) -> Self {
        // Les `Display` des erreurs ne citent aucun contenu : l'erreur est journalisée telle
        // quelle, sauf celle du trousseau, déjà réduite à sa nature.
        if !matches!(error, SessionError::KeyringUnavailable) {
            tracing::warn!(%error, "commande refusée");
        }
        match error {
            SessionError::PinLocked { retry_after } => Self {
                retry_after_seconds: Some(ceil_seconds(retry_after)),
                ..Self::code(IpcErrorCode::PinLocked)
            },
            SessionError::Storage(error) => storage(&error),
            SessionError::Agent(error) => agent(&error),
            other => Self::code(session_code(&other)),
        }
    }
}

const fn session_code(error: &SessionError) -> IpcErrorCode {
    match error {
        SessionError::NoActiveProfile => IpcErrorCode::NoActiveProfile,
        SessionError::TurnInProgress => IpcErrorCode::TurnInProgress,
        SessionError::MessageTooLong => IpcErrorCode::MessageTooLong,
        SessionError::PinRejected => IpcErrorCode::PinRejected,
        SessionError::PinLocked { .. } => IpcErrorCode::PinLocked,
        SessionError::CannotResetOwnPin => IpcErrorCode::CannotResetOwnPin,
        SessionError::InvalidProfileId(_) => IpcErrorCode::InvalidProfileId,
        SessionError::InvalidDisplayName(_) => IpcErrorCode::InvalidDisplayName,
        SessionError::UnknownCapability => IpcErrorCode::UnknownCapability,
        SessionError::UnavailableCapability => IpcErrorCode::UnavailableCapability,
        SessionError::UnknownAutonomy => IpcErrorCode::UnknownAutonomy,
        SessionError::InvalidBudget => IpcErrorCode::InvalidBudget,
        SessionError::ProfileOpen => IpcErrorCode::ProfileOpen,
        SessionError::ApiKeyMissing => IpcErrorCode::ApiKeyMissing,
        SessionError::InvalidApiKeyFormat => IpcErrorCode::InvalidApiKeyFormat,
        SessionError::ConfirmationUnknown => IpcErrorCode::ConfirmationUnknown,
        SessionError::KeyringUnavailable => IpcErrorCode::KeyringUnavailable,
        SessionError::Autostart(_) => IpcErrorCode::AutostartUnavailable,
        SessionError::UnknownApplication => IpcErrorCode::UnknownApplication,
        SessionError::InvalidSite => IpcErrorCode::InvalidSite,
        SessionError::InvalidMemory => IpcErrorCode::InvalidMemory,
        SessionError::InvalidRoutine => IpcErrorCode::InvalidRoutine,
        SessionError::TooManyRoutines => IpcErrorCode::TooManyRoutines,
        SessionError::RoutineNotDue => IpcErrorCode::RoutineNotDue,
        SessionError::AppCatalog(_) => IpcErrorCode::ApplicationsUnavailable,
        SessionError::FolderRefused => IpcErrorCode::FolderRefused,
        SessionError::BackupFolderRefused => IpcErrorCode::BackupFolderRefused,
        SessionError::FolderAlreadyAllowed => IpcErrorCode::FolderAlreadyAllowed,
        SessionError::FolderChoiceExpired => IpcErrorCode::FolderChoiceExpired,
        SessionError::TooManyFolders => IpcErrorCode::TooManyFolders,
        SessionError::FolderSystem(_) => IpcErrorCode::FolderUnavailable,
        SessionError::UnknownLink => IpcErrorCode::UnknownLink,
        SessionError::Link(_) => IpcErrorCode::LinkUnavailable,
        SessionError::VoiceDisabled => IpcErrorCode::VoiceDisabled,
        SessionError::VoiceNotInstalled => IpcErrorCode::VoiceNotInstalled,
        SessionError::Voice(error) => voice(*error),
        SessionError::Storage(_) => IpcErrorCode::Storage,
        // L'interface ne propose que les voix qui existent.
        SessionError::Agent(_) | SessionError::UnknownVoice | SessionError::Internal => {
            IpcErrorCode::Internal
        }
    }
}

const fn voice(error: VoiceError) -> IpcErrorCode {
    match error {
        VoiceError::Microphone => IpcErrorCode::MicrophoneUnavailable,
        VoiceError::MicrophoneDenied => IpcErrorCode::MicrophoneDenied,
        VoiceError::ModelsMissing => IpcErrorCode::VoiceNotInstalled,
        VoiceError::Recognition => IpcErrorCode::SpeechUnavailable,
        VoiceError::Loudspeaker => IpcErrorCode::LoudspeakerUnavailable,
        VoiceError::Synthesis => IpcErrorCode::ReadingFailed,
        // Un arrêt demandé n'est pas transmis comme une erreur.
        VoiceError::Download | VoiceError::Cancelled => IpcErrorCode::VoiceDownloadFailed,
        VoiceError::Disk => IpcErrorCode::VoiceDiskFailed,
    }
}

fn storage(error: &StorageError) -> IpcError {
    IpcError::code(match error {
        StorageError::ProfileNotFound => IpcErrorCode::ProfileNotFound,
        StorageError::ProfileAlreadyExists => IpcErrorCode::ProfileAlreadyExists,
        StorageError::DisplayNameTaken => IpcErrorCode::DisplayNameTaken,
        StorageError::InvalidPin(_) => IpcErrorCode::InvalidPinFormat,
        StorageError::OwnPinReset => IpcErrorCode::CannotResetOwnPin,
        StorageError::NoPinToReset => IpcErrorCode::NoPinToReset,
        StorageError::SchemaTooNew => IpcErrorCode::DataTooNew,
        StorageError::MemoryNotFound => IpcErrorCode::MemoryNotFound,
        StorageError::MemoryChanged => IpcErrorCode::MemoryChanged,
        StorageError::RoutineNotFound => IpcErrorCode::RoutineNotFound,
        StorageError::DatabaseMissing => IpcErrorCode::ProfileDataMissing,
        StorageError::BackupMissing => IpcErrorCode::BackupMissing,
        StorageError::DamagedBackup => IpcErrorCode::BackupDamaged,
        _ => IpcErrorCode::Storage,
    })
}

fn agent(error: &AgentError) -> IpcError {
    let code = match error {
        AgentError::EmptyMessage => IpcErrorCode::EmptyMessage,
        AgentError::BudgetExhausted => IpcErrorCode::BudgetExhausted,
        AgentError::InvalidApiKey => IpcErrorCode::InvalidApiKey,
        AgentError::CreditExhausted => IpcErrorCode::CreditExhausted,
        AgentError::RateLimited => IpcErrorCode::RateLimited,
        AgentError::Overloaded => IpcErrorCode::Overloaded,
        AgentError::Network => IpcErrorCode::Network,
        AgentError::Timeout => IpcErrorCode::Timeout,
        AgentError::Api { status } => {
            return IpcError {
                status: Some(*status),
                ..IpcError::code(IpcErrorCode::ApiError)
            };
        }
        AgentError::InvalidResponse => IpcErrorCode::ApiError,
        AgentError::Storage(error) => return storage(error),
        _ => IpcErrorCode::Internal,
    };
    IpcError::code(code)
}

/// Durée arrondie à la seconde supérieure : l'interface n'invite pas à réessayer trop tôt.
fn ceil_seconds(duration: jiff::SignedDuration) -> u64 {
    let seconds = duration.as_secs() + i64::from(duration.subsec_nanos() > 0);
    u64::try_from(seconds).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use serde_json::json;

    use super::*;

    fn json_of(error: SessionError) -> serde_json::Value {
        serde_json::to_value(IpcError::from(error)).expect("erreur sérialisée")
    }

    /// Tous les codes, tenus à jour à la main : le `match` de `listed` force seulement à classer
    /// un nouveau code, pas à l'ajouter ici.
    const ALL_CODES: [IpcErrorCode; 65] = [
        IpcErrorCode::NoActiveProfile,
        IpcErrorCode::TurnInProgress,
        IpcErrorCode::EmptyMessage,
        IpcErrorCode::MessageTooLong,
        IpcErrorCode::PinRejected,
        IpcErrorCode::PinLocked,
        IpcErrorCode::InvalidPinFormat,
        IpcErrorCode::CannotResetOwnPin,
        IpcErrorCode::NoPinToReset,
        IpcErrorCode::InvalidProfileId,
        IpcErrorCode::InvalidDisplayName,
        IpcErrorCode::UnknownCapability,
        IpcErrorCode::UnavailableCapability,
        IpcErrorCode::UnknownAutonomy,
        IpcErrorCode::InvalidBudget,
        IpcErrorCode::ProfileNotFound,
        IpcErrorCode::ProfileAlreadyExists,
        IpcErrorCode::DisplayNameTaken,
        IpcErrorCode::DataTooNew,
        IpcErrorCode::ApiKeyMissing,
        IpcErrorCode::InvalidApiKeyFormat,
        IpcErrorCode::ProfileOpen,
        IpcErrorCode::ConfirmationUnknown,
        IpcErrorCode::BudgetExhausted,
        IpcErrorCode::InvalidApiKey,
        IpcErrorCode::CreditExhausted,
        IpcErrorCode::RateLimited,
        IpcErrorCode::Overloaded,
        IpcErrorCode::Network,
        IpcErrorCode::Timeout,
        IpcErrorCode::ApiError,
        IpcErrorCode::KeyringUnavailable,
        IpcErrorCode::AutostartUnavailable,
        IpcErrorCode::UnknownApplication,
        IpcErrorCode::InvalidSite,
        IpcErrorCode::InvalidMemory,
        IpcErrorCode::MemoryNotFound,
        IpcErrorCode::MemoryChanged,
        IpcErrorCode::InvalidRoutine,
        IpcErrorCode::TooManyRoutines,
        IpcErrorCode::RoutineNotDue,
        IpcErrorCode::RoutineNotFound,
        IpcErrorCode::ApplicationsUnavailable,
        IpcErrorCode::FolderRefused,
        IpcErrorCode::BackupFolderRefused,
        IpcErrorCode::BackupMissing,
        IpcErrorCode::BackupDamaged,
        IpcErrorCode::ProfileDataMissing,
        IpcErrorCode::FolderAlreadyAllowed,
        IpcErrorCode::FolderChoiceExpired,
        IpcErrorCode::TooManyFolders,
        IpcErrorCode::FolderUnavailable,
        IpcErrorCode::UnknownLink,
        IpcErrorCode::LinkUnavailable,
        IpcErrorCode::VoiceDisabled,
        IpcErrorCode::VoiceNotInstalled,
        IpcErrorCode::MicrophoneUnavailable,
        IpcErrorCode::MicrophoneDenied,
        IpcErrorCode::SpeechUnavailable,
        IpcErrorCode::LoudspeakerUnavailable,
        IpcErrorCode::ReadingFailed,
        IpcErrorCode::VoiceDownloadFailed,
        IpcErrorCode::VoiceDiskFailed,
        IpcErrorCode::Storage,
        IpcErrorCode::Internal,
    ];

    #[allow(clippy::too_many_lines, reason = "une ligne par code")]
    const fn listed(code: IpcErrorCode) -> bool {
        match code {
            IpcErrorCode::NoActiveProfile
            | IpcErrorCode::TurnInProgress
            | IpcErrorCode::EmptyMessage
            | IpcErrorCode::MessageTooLong
            | IpcErrorCode::PinRejected
            | IpcErrorCode::PinLocked
            | IpcErrorCode::InvalidPinFormat
            | IpcErrorCode::CannotResetOwnPin
            | IpcErrorCode::NoPinToReset
            | IpcErrorCode::InvalidProfileId
            | IpcErrorCode::InvalidDisplayName
            | IpcErrorCode::UnknownCapability
            | IpcErrorCode::UnavailableCapability
            | IpcErrorCode::UnknownAutonomy
            | IpcErrorCode::InvalidBudget
            | IpcErrorCode::ProfileNotFound
            | IpcErrorCode::ProfileAlreadyExists
            | IpcErrorCode::DisplayNameTaken
            | IpcErrorCode::DataTooNew
            | IpcErrorCode::ApiKeyMissing
            | IpcErrorCode::InvalidApiKeyFormat
            | IpcErrorCode::ProfileOpen
            | IpcErrorCode::ConfirmationUnknown
            | IpcErrorCode::BudgetExhausted
            | IpcErrorCode::InvalidApiKey
            | IpcErrorCode::CreditExhausted
            | IpcErrorCode::RateLimited
            | IpcErrorCode::Overloaded
            | IpcErrorCode::Network
            | IpcErrorCode::Timeout
            | IpcErrorCode::ApiError
            | IpcErrorCode::KeyringUnavailable
            | IpcErrorCode::AutostartUnavailable
            | IpcErrorCode::UnknownApplication
            | IpcErrorCode::InvalidSite
            | IpcErrorCode::InvalidMemory
            | IpcErrorCode::MemoryNotFound
            | IpcErrorCode::MemoryChanged
            | IpcErrorCode::InvalidRoutine
            | IpcErrorCode::TooManyRoutines
            | IpcErrorCode::RoutineNotDue
            | IpcErrorCode::RoutineNotFound
            | IpcErrorCode::ApplicationsUnavailable
            | IpcErrorCode::FolderRefused
            | IpcErrorCode::BackupFolderRefused
            | IpcErrorCode::BackupMissing
            | IpcErrorCode::BackupDamaged
            | IpcErrorCode::ProfileDataMissing
            | IpcErrorCode::FolderAlreadyAllowed
            | IpcErrorCode::FolderChoiceExpired
            | IpcErrorCode::TooManyFolders
            | IpcErrorCode::FolderUnavailable
            | IpcErrorCode::UnknownLink
            | IpcErrorCode::LinkUnavailable
            | IpcErrorCode::VoiceDisabled
            | IpcErrorCode::VoiceNotInstalled
            | IpcErrorCode::MicrophoneUnavailable
            | IpcErrorCode::MicrophoneDenied
            | IpcErrorCode::SpeechUnavailable
            | IpcErrorCode::LoudspeakerUnavailable
            | IpcErrorCode::ReadingFailed
            | IpcErrorCode::VoiceDownloadFailed
            | IpcErrorCode::VoiceDiskFailed
            | IpcErrorCode::Storage
            | IpcErrorCode::Internal => true,
        }
    }

    #[test]
    fn should_translate_every_code_when_interface_shows_error() {
        // Arrange
        let translations = include_str!("../../../../src/i18n/fr/ipc.ts");

        // Act
        let missing: Vec<String> = ALL_CODES
            .iter()
            .filter(|code| listed(**code))
            .map(|code| serde_json::to_value(code).expect("code sérialisé"))
            .filter_map(|code| code.as_str().map(|code| format!("ipc.error.{code}")))
            .filter(|key| !translations.contains(&format!("\"{key}\"")))
            .collect();

        // Assert
        assert!(
            missing.is_empty(),
            "textes absents de fr/ipc.ts : {missing:?}"
        );
    }

    #[test]
    fn should_send_code_only_when_business_error() {
        // Arrange
        let error = SessionError::TurnInProgress;

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(sent, json!({ "code": "TURN_IN_PROGRESS" }));
    }

    #[test]
    fn should_round_retry_delay_up_when_pin_locked() {
        // Arrange
        let error = SessionError::PinLocked {
            retry_after: SignedDuration::from_millis(30_500),
        };

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(
            sent,
            json!({ "code": "PIN_LOCKED", "retryAfterSeconds": 31 })
        );
    }

    #[test]
    fn should_send_http_status_when_api_fails() {
        // Arrange
        let error = SessionError::Agent(AgentError::Api { status: 529 });

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(sent, json!({ "code": "API_ERROR", "status": 529 }));
    }

    #[test]
    fn should_name_storage_cause_when_agent_storage_fails() {
        // Arrange
        let error = SessionError::Agent(AgentError::Storage(StorageError::SchemaTooNew));

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(sent, json!({ "code": "DATA_TOO_NEW" }));
    }

    #[test]
    fn should_hide_internal_error_when_system_error() {
        // Arrange
        let error = SessionError::Storage(StorageError::WalUnavailable);

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(sent, json!({ "code": "STORAGE" }));
    }

    #[test]
    fn should_map_budget_exhaustion_when_agent_refuses() {
        // Arrange
        let error = SessionError::Agent(AgentError::BudgetExhausted);

        // Act
        let sent = json_of(error);

        // Assert
        assert_eq!(sent, json!({ "code": "BUDGET_EXHAUSTED" }));
    }
}
