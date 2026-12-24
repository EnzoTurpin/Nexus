//! Restauration d'un profil depuis une sauvegarde (ADR-0024, D7), à l'écran des profils.

use std::path::{Path, PathBuf};

use jiff::civil::Date;
use nexus_agent::SecretString;
use nexus_core::ProfileId;
use nexus_storage::{Backups, Installation, ProfileStore, installations_in};

use crate::backups::SecondPlace;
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
        let second = self.second_place().await?;
        let data_dir = self.data_dir.clone();
        blocking(move || {
            let mut copies = days_in(&Backups::local(&data_dir), BackupPlace::Computer, None, &id)?;
            let Some(second) = second else {
                return Ok(copies);
            };
            // Un lecteur vide ou une clé abîmée n'empêche pas de restaurer depuis le PC.
            match copies_outside(&second, &id) {
                Ok(outside) => copies.extend(outside),
                Err(error) => tracing::warn!(%error, "dossier des sauvegardes illisible"),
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
        let second = self.second_place().await?;
        let (data_dir, now): (PathBuf, _) = (self.data_dir.clone(), self.clock.now());
        // Les rappels d'avant ne sonnent plus : la base restaurée en numérote d'autres.
        let _alarms = self.alarm_lock.lock().await;
        let restored = blocking(move || {
            let backups = backups_of(&copy, &data_dir, second.as_ref())
                .ok_or(nexus_storage::StorageError::BackupMissing)?;
            backups.restore(&data_dir, day, &unlocked, now)?;
            Ok(ProfileStore::open(&data_dir, &unlocked)?.pending_alarms()?)
        })
        .await;
        let alarms = restored?;
        self.with_registry(move |registry| {
            registry.forget_alarms(&id)?;
            Ok(registry.replace_alarms(&id, &alarms)?)
        })
        .await?;
        drop(slot);
        Ok(())
    }
}

/// Copies du dossier choisi : celles de cette installation, puis des autres.
fn copies_outside(
    second: &SecondPlace,
    id: &ProfileId,
) -> Result<Vec<BackupCopyDto>, SessionError> {
    let mut copies = Vec::new();
    if let Some(own) = second.backups() {
        copies.extend(days_in(&own, BackupPlace::Folder, None, id)?);
    }
    let chosen = Path::new(&second.folder);
    for other in installations_in(chosen)? {
        if other != second.installation {
            let backups = Backups::in_folder(chosen, &other);
            copies.extend(days_in(&backups, BackupPlace::Folder, Some(&other), id)?);
        }
    }
    Ok(copies)
}

fn days_in(
    backups: &Backups,
    place: BackupPlace,
    installation: Option<&Installation>,
    id: &ProfileId,
) -> Result<Vec<BackupCopyDto>, SessionError> {
    let days = backups.days_of(id)?;
    Ok(days
        .iter()
        .map(|day| BackupCopyDto {
            place,
            installation: installation.map(|other| other.as_str().to_owned()),
            day: day.to_string(),
        })
        .collect())
}

/// Sauvegardes d'où vient `copy` ; aucune si le disque choisi est absent ou le nom impossible.
fn backups_of(
    copy: &BackupCopyDto,
    data_dir: &Path,
    second: Option<&SecondPlace>,
) -> Option<Backups> {
    match (copy.place, &copy.installation) {
        (BackupPlace::Computer, _) => Some(Backups::local(data_dir)),
        (BackupPlace::Folder, None) => second?.backups(),
        (BackupPlace::Folder, Some(other)) => {
            let other = Installation::parse(other)?;
            Some(Backups::in_folder(Path::new(&second?.folder), &other))
                .filter(Backups::is_reachable)
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use nexus_storage::ReminderDraft;

    use super::*;
    use crate::test_support::{Harness, now, pin, unlocked_harness};

    fn today() -> BackupCopyDto {
        BackupCopyDto {
            place: BackupPlace::Computer,
            installation: None,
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
    async fn should_forget_later_reminder_when_profile_restored() {
        // Arrange
        let harness = unlocked_harness().await;
        harness.core.back_up().await.expect("sauvegardé");
        let session = harness.core.active().await.expect("session ouverte");
        let later = ReminderDraft {
            text: "appeler Maman".to_owned(),
            due_at: now() + SignedDuration::from_hours(1),
        };
        let added = session
            .store
            .lock()
            .expect("verrou libre")
            .add_reminder(&later, now());
        added.expect("rappel programmé");
        drop(session);
        harness.core.lock_profile().await.expect("verrouillé");

        // Act
        harness
            .core
            .restore_profile("melvyn", today(), pin())
            .await
            .expect("restauré");

        // Assert
        let next = harness
            .core
            .with_registry(|registry| Ok(registry.next_alarm()?))
            .await;
        assert_eq!(next.expect("index lu"), None);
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
