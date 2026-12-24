//! Erreurs de la session, distinctes selon qu'elles sont attendues ou non.

use jiff::SignedDuration;
use nexus_agent::AgentError;
use nexus_core::{DisplayNameError, ProfileIdError};
use nexus_storage::StorageError;

use crate::apps::AppCatalogError;
use crate::autostart::AutostartError;
use crate::folders::FolderSystemError;
use crate::links::LinkError;
use crate::voice::VoiceError;

/// Erreur d'une opération de la session.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    // Erreurs métier : attendues, présentées à l'utilisateur.
    #[error("aucun profil déverrouillé")]
    NoActiveProfile,
    #[error("un tour est déjà en cours")]
    TurnInProgress,
    #[error("message trop long")]
    MessageTooLong,
    #[error("PIN refusé")]
    PinRejected,
    #[error("PIN verrouillé après trop d'erreurs")]
    PinLocked { retry_after: SignedDuration },
    #[error("un profil ne réinitialise pas son propre PIN")]
    CannotResetOwnPin,
    #[error("identifiant de profil invalide")]
    InvalidProfileId(#[from] ProfileIdError),
    #[error("nom affiché invalide")]
    InvalidDisplayName(#[from] DisplayNameError),
    #[error("capacité inconnue")]
    UnknownCapability,
    /// Aucun outil n'exerce encore cette capacité : la consentir n'aurait aucun effet.
    #[error("capacité sans outil")]
    UnavailableCapability,
    #[error("autonomie inconnue")]
    UnknownAutonomy,
    #[error("budget mensuel hors bornes")]
    InvalidBudget,
    #[error("aucune clé d'API enregistrée")]
    ApiKeyMissing,
    #[error("clé d'API mal formée")]
    InvalidApiKeyFormat,
    /// La clé ne change pas pendant qu'un profil est ouvert (ADR-0014, précisions de l'étape 5).
    #[error("un profil est ouvert")]
    ProfileOpen,
    #[error("demande de confirmation inconnue ou expirée")]
    ConfirmationUnknown,
    /// L'application n'est ni proposée, ni déjà bloquée.
    #[error("application inconnue")]
    UnknownApplication,
    /// Ce n'est pas le nom d'un site d'Internet, ou la liste est trop longue.
    #[error("site invalide")]
    InvalidSite,
    /// Vide, trop long ou sur plusieurs lignes.
    #[error("souvenir invalide")]
    InvalidMemory,
    #[error("routine hors des bornes permises")]
    InvalidRoutine,
    #[error("trop de routines")]
    TooManyRoutines,
    /// Déjà exécutée ou écartée, ou suspendue.
    #[error("aucune échéance de cette routine n'attend")]
    RoutineNotDue,
    /// Disque entier, dossier du système, de configuration ou de NEXUS, ou partage réseau.
    #[error("dossier refusé")]
    FolderRefused,
    #[error("dossier refusé pour les sauvegardes")]
    BackupFolderRefused,
    /// Le dossier, ou un dossier qui le contient, est déjà autorisé.
    #[error("dossier déjà autorisé")]
    FolderAlreadyAllowed,
    /// La fenêtre de choix est restée ouverte trop longtemps après la saisie du PIN.
    #[error("choix du dossier expiré")]
    FolderChoiceExpired,
    #[error("trop de dossiers autorisés")]
    TooManyFolders,
    /// L'adresse ne vient pas d'une recherche de la conversation ouverte.
    #[error("adresse inconnue")]
    UnknownLink,
    /// Le profil n'a pas activé la voix.
    #[error("voix désactivée")]
    VoiceDisabled,
    /// Les modèles de voix ne sont pas sur le PC.
    #[error("modèles de voix absents")]
    VoiceNotInstalled,
    /// Aucune voix ne porte ce numéro.
    #[error("voix inconnue")]
    UnknownVoice,
    // Erreurs système : inattendues.
    /// Le Gestionnaire d'identifiants a échoué. Son erreur n'est pas gardée : elle peut citer
    /// le secret.
    #[error("Gestionnaire d'identifiants indisponible")]
    KeyringUnavailable,
    #[error("démarrage avec Windows indisponible")]
    Autostart(#[from] AutostartError),
    #[error("liste des applications indisponible")]
    AppCatalog(#[from] AppCatalogError),
    #[error("dossier inaccessible")]
    FolderSystem(#[from] FolderSystemError),
    #[error("navigateur indisponible")]
    Link(#[from] LinkError),
    /// Le micro, les modèles ou la reconnaissance de la parole ont échoué.
    #[error("voix indisponible : {0}")]
    Voice(#[from] VoiceError),
    #[error("erreur du stockage")]
    Storage(#[from] StorageError),
    #[error("erreur de l'agent")]
    Agent(#[from] AgentError),
    /// Une tâche de fond a paniqué, ou un verrou est empoisonné.
    #[error("état interne indisponible")]
    Internal,
}
