//! Restauration d'un profil depuis une sauvegarde (ADR-0024, D7), à l'écran des profils.

use std::path::{Path, PathBuf};

use jiff::civil::Date;
use nexus_agent::SecretString;
use nexus_core::ProfileId;
use nexus_storage::Backups;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::ipc::{BackupCopyDto, BackupPlace};

impl AppCore {
    /// Copies du profil `id`, sur le PC puis dans le dossier choisi s'il est branché, la plus
    /// récente d'abord.
    ///
    /// # Errors
    ///
    /// Identifiant invalide, ou dossier des sauvegardes illisible.
    pub async fn profile_backups(&self, id: &str) -> Result<Vec<BackupCopyDto>, SessionError> {
        let id: ProfileId = id.parse()?;
        let folder = self.backup_folder().await?;
        let data_dir = self.data_dir.clone();
        blocking(move || {
            let mut copies = Vec::new();
            for place in [BackupPlace::Computer, BackupPlace::Folder] {
                if let Some(backups) = backups_in(place, &data_dir, folder.as_deref()) {
                    copies.extend(backups.days_of(&id)?.iter().map(|day| BackupCopyDto {
                        place,
                        day: day.to_string(),
                    }));
                }
            }
            Ok(copies)
        })
        .await
    }

    /// Remplace les données du profil `id` par la copie choisie, PIN vérifié. L'état remplacé est
    /// gardé sept jours. Le verrou de la session est tenu jusqu'au bout : aucun profil ne s'ouvre
    /// pendant l'échange, et aucune sauvegarde ne le lit à moitié.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert, PIN refusé ou verrouillé, copie
    /// absente, abîmée ou trop récente : le profil est alors inchangé.
    pub async fn restore_profile(
        &self,
        id: &str,
        copy: BackupCopyDto,
        pin: Option<SecretString>,
    ) -> Result<(), SessionError> {
        let id: ProfileId = id.parse()?;
        let day: Date = copy
            .day
            .parse()
            .map_err(|_not_a_day| nexus_storage::StorageError::BackupMissing)?;
        let slot = self.session.lock().await;
        if slot.is_some() {
            return Err(SessionError::ProfileOpen);
        }
        let unlocked = self.unlock_again(&id, pin).await?;
        let _backup = self.backup_lock.lock().await;
        let folder = self.backup_folder().await?;
        let (data_dir, now): (PathBuf, _) = (self.data_dir.clone(), self.clock.now());
        blocking(move || {
            let backups = backups_in(copy.place, &data_dir, folder.as_deref())
                .ok_or(nexus_storage::StorageError::BackupMissing)?;
            Ok(backups.restore(&data_dir, day, &unlocked, now)?)
        })
        .await?;
        drop(slot);
        Ok(())
    }
}

/// Sauvegardes de `place` ; aucune si le dossier choisi est absent.
fn backups_in(place: BackupPlace, data_dir: &Path, folder: Option<&str>) -> Option<Backups> {
    match place {
        BackupPlace::Computer => Some(Backups::local(data_dir)),
        BackupPlace::Folder => folder
            .map(|folder| Backups::in_folder(Path::new(folder)))
            .filter(Backups::is_reachable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Harness, pin, unlocked_harness};

    fn today() -> BackupCopyDto {
        BackupCopyDto {
            place: BackupPlace::Computer,
            day: "2026-12-20".to_owned(),
        }
    }

    /// Profil `melvyn` sauvegardé, puis fermé.
    async fn saved_and_locked() -> Harness {
        let harness = unlocked_harness().await;
        harness.core.back_up().await.expect("sauvegardé");
        harness.core.lock_profile().await.expect("verrouillé");
        harness
    }

    #[tokio::test]
    async fn should_list_copies_when_profile_was_saved() {
        // Arrange
        let harness = saved_and_locked().await;

        // Act
        let copies = harness.core.profile_backups("melvyn").await;

        // Assert
        assert_eq!(copies.expect("copies lues"), [today()]);
    }

    #[tokio::test]
    async fn should_open_profile_when_it_was_restored() {
        // Arrange
        let harness = saved_and_locked().await;

        // Act
        let restored = harness.core.restore_profile("melvyn", today(), pin()).await;

        // Assert
        assert!(restored.is_ok());
        assert!(harness.core.unlock_profile("melvyn", pin()).await.is_ok());
    }

    #[tokio::test]
    async fn should_refuse_restore_when_pin_is_wrong() {
        // Arrange
        let harness = saved_and_locked().await;
        let wrong = Some(SecretString::from("0000"));

        // Act
        let restored = harness.core.restore_profile("melvyn", today(), wrong).await;

        // Assert
        assert!(matches!(restored, Err(SessionError::PinRejected)));
    }

    #[tokio::test]
    async fn should_refuse_restore_when_profile_open() {
        // Arrange
        let harness = unlocked_harness().await;
        harness.core.back_up().await.expect("sauvegardé");

        // Act
        let restored = harness.core.restore_profile("melvyn", today(), pin()).await;

        // Assert
        assert!(matches!(restored, Err(SessionError::ProfileOpen)));
    }

    #[tokio::test]
    async fn should_refuse_restore_when_day_is_a_path() {
        // Arrange
        let harness = saved_and_locked().await;
        let copy = BackupCopyDto {
            day: r"..\..".to_owned(),
            ..today()
        };

        // Act
        let restored = harness.core.restore_profile("melvyn", copy, pin()).await;

        // Assert
        assert!(restored.is_err());
    }
}
