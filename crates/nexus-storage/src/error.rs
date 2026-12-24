//! Erreurs du stockage.
//!
//! Aucune variante ne porte de contenu : ni message, ni souvenir, ni PIN.

use nexus_core::PinFormatError;
use rusqlite::{ErrorCode, ffi};

/// Échec d'une opération de stockage.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    // Erreurs métier : attendues, présentées à l'utilisateur.
    #[error("profil introuvable")]
    ProfileNotFound,
    #[error("profil déjà existant")]
    ProfileAlreadyExists,
    /// Un autre profil porte un nom qui se lit pareil.
    #[error("nom affiché déjà pris")]
    DisplayNameTaken,
    #[error("réglages d'un autre profil que celui déverrouillé")]
    ProfileMismatch,
    #[error("réinitialisation de son propre PIN")]
    OwnPinReset,
    /// Le profil visé n'a pas de PIN : une trace de réinitialisation serait trompeuse.
    #[error("réinitialisation d'un profil sans PIN")]
    NoPinToReset,
    #[error("PIN invalide")]
    InvalidPin(#[from] PinFormatError),
    #[error("une conversation est déjà ouverte")]
    ConversationAlreadyOpen,
    #[error("conversation absente ou archivée")]
    ConversationNotOpen,
    #[error("compaction incohérente avec l'historique")]
    InvalidCompaction,
    #[error("changement de configuration sans compaction complète")]
    ConfigurationRequiresFullCompaction,
    #[error("souvenir introuvable")]
    MemoryNotFound,
    #[error("souvenir vide")]
    EmptyMemory,
    /// Le souvenir a changé depuis qu'il a été montré à l'utilisateur.
    #[error("souvenir modifié entre-temps")]
    MemoryChanged,
    #[error("note introuvable")]
    NoteNotFound,
    #[error("note vide")]
    EmptyNote,
    /// La note a changé depuis qu'elle a été montrée à l'utilisateur.
    #[error("note modifiée entre-temps")]
    NoteChanged,
    #[error("tâche introuvable")]
    TaskNotFound,
    #[error("tâche vide")]
    EmptyTask,
    /// La tâche a changé depuis qu'elle a été montrée à l'utilisateur.
    #[error("tâche modifiée entre-temps")]
    TaskChanged,
    #[error("rappel introuvable")]
    ReminderNotFound,
    #[error("rappel vide")]
    EmptyReminder,
    /// Le rappel a changé, ou a déjà sonné, depuis qu'il a été montré à l'utilisateur.
    #[error("rappel modifié entre-temps")]
    ReminderChanged,
    #[error("trop de rappels en attente")]
    TooManyReminders,
    #[error("routine introuvable")]
    RoutineNotFound,
    /// La base d'un profil déjà sauvegardé n'est plus là : la recréer vide cacherait la perte.
    #[error("base du profil disparue")]
    DatabaseMissing,
    #[error("aucune sauvegarde de ce profil ce jour-là")]
    BackupMissing,
    #[error("base créée par une version plus récente de NEXUS")]
    SchemaTooNew,
    // Erreurs système : inattendues.
    #[error("erreur SQLite")]
    Sqlite(#[from] rusqlite::Error),
    #[error("accès au dossier de données impossible")]
    Io(#[from] std::io::Error),
    #[error("hachage du PIN impossible")]
    PinHash(#[source] argon2::password_hash::Error),
    /// Une copie relue juste après son écriture n'est pas une base saine.
    #[error("copie d'une base abîmée")]
    DamagedBackup,
    #[error("mode WAL indisponible pour cette base")]
    WalUnavailable,
    #[error("valeur stockée invalide")]
    CorruptValue,
    #[error("valeur hors des limites de la base")]
    OutOfRange,
}

/// Lecture refusée par le disque : secteur illisible, fichier plus court que prévu ou système de fichiers
/// abîmé.
const UNREADABLE: [i32; 3] = [
    ffi::SQLITE_IOERR_READ,
    ffi::SQLITE_IOERR_SHORT_READ,
    ffi::SQLITE_IOERR_CORRUPTFS,
];

impl StorageError {
    /// Vrai si le fichier lui-même est abîmé, et non le disque plein ou la base occupée.
    pub(crate) fn is_damage(&self) -> bool {
        match self {
            Self::DamagedBackup => true,
            Self::Sqlite(error) => {
                let code = error.sqlite_error().map(|error| error.extended_code);
                matches!(
                    error.sqlite_error_code(),
                    Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                ) || code.is_some_and(|code| UNREADABLE.contains(&code.get()))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sqlite(code: i32) -> StorageError {
        rusqlite::Error::SqliteFailure(ffi::Error::new(code), None).into()
    }

    #[test]
    fn should_be_damage_when_disk_cannot_read_a_sector() {
        // Act
        let is_damage = sqlite(ffi::SQLITE_IOERR_READ).is_damage();

        // Assert
        assert!(is_damage);
    }

    #[test]
    fn should_not_be_damage_when_disk_is_full() {
        // Act
        let is_damage = sqlite(ffi::SQLITE_FULL).is_damage();

        // Assert
        assert!(!is_damage);
    }
}
