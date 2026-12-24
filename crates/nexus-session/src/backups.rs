//! Sauvegarde quotidienne des bases (ADR-0024) : sur le PC, puis dans le dossier choisi dans les
//! paramètres généraux s'il est branché.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jiff::civil::Date;
use nexus_core::{Profile, paris_time};
use nexus_storage::{BACKUP_FOLDER_NAME, Backups, Installation};

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::folder_filter::{covers, ordinary};
use crate::folders::FolderSystem;
use crate::ipc::BackupStatusDto;

const BETWEEN_CHECKS: Duration = Duration::from_secs(60 * 60);

/// Second emplacement choisi, et nom de cette installation parmi ceux qui s'y sauvegardent.
#[derive(Clone)]
pub(crate) struct SecondPlace {
    pub(crate) folder: String,
    pub(crate) installation: Installation,
}

impl SecondPlace {
    /// Sauvegardes de cette installation, si le disque est là et porte son dossier.
    pub(crate) fn backups(&self) -> Option<Backups> {
        Some(Backups::in_folder(
            Path::new(&self.folder),
            &self.installation,
        ))
        .filter(Backups::is_reachable)
    }
}

impl AppCore {
    /// Sauvegarde au lancement, puis vérifie toutes les heures si un nouveau jour a commencé ou si
    /// le disque choisi est revenu.
    pub async fn run_backups(&self) {
        loop {
            if let Err(error) = self.back_up().await {
                tracing::warn!(%error, "sauvegarde du jour en échec");
            }
            tokio::time::sleep(BETWEEN_CHECKS).await;
        }
    }

    /// Fait les sauvegardes du jour qui manquent.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si une copie échoue.
    pub async fn back_up(&self) -> Result<(), SessionError> {
        let _turn = self.backup_lock.lock().await;
        let second = self.second_place().await?;
        let day = self.today();
        let data_dir = self.data_dir.clone();
        blocking(move || save_all(&data_dir, second.as_ref(), day)).await
    }

    /// Dernières sauvegardes, dossier choisi et profils qui ne se copient plus.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si le registre ou le dossier de données ne se lit pas.
    pub async fn backup_status(&self) -> Result<BackupStatusDto, SessionError> {
        let second = self.second_place().await?;
        let profiles = self.with_registry(|registry| Ok(registry.list()?)).await?;
        let day = self.today();
        let data_dir = self.data_dir.clone();
        blocking(move || describe(&data_dir, second, &profiles, day)).await
    }

    /// Demande un dossier à l'utilisateur et y recopie la sauvegarde du jour. Rend rien s'il n'en
    /// choisit pas. Réservé à l'écran des profils, comme la clé d'API.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert avant ou après le choix,
    /// [`SessionError::BackupFolderRefused`] pour un dossier de Windows, de NEXUS, du réseau ou des
    /// sauvegardes elles-mêmes, système ou stockage en échec.
    pub async fn choose_backup_folder(
        &self,
        system: Arc<dyn FolderSystem>,
    ) -> Result<Option<BackupStatusDto>, SessionError> {
        // Une seule fenêtre de choix à la fois.
        let _choosing = self.folder_choice.lock().await;
        if self.session.lock().await.is_some() {
            return Err(SessionError::ProfileOpen);
        }
        let Some(folder) = blocking(move || pick(system.as_ref())).await? else {
            return Ok(None);
        };
        self.change_backup_folder(Some(folder)).await?;
        self.back_up().await?;
        self.backup_status().await.map(Some)
    }

    /// Arrête la seconde copie. Ce qui est déjà sur le disque choisi y reste.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert, ou stockage en échec.
    pub async fn forget_backup_folder(&self) -> Result<BackupStatusDto, SessionError> {
        self.change_backup_folder(None).await?;
        self.backup_status().await
    }

    /// Retient `folder`, si aucun profil n'est ouvert : le verrou de la session reste tenu jusqu'à
    /// la fin de l'écriture.
    async fn change_backup_folder(&self, folder: Option<String>) -> Result<(), SessionError> {
        let slot = self.session.lock().await;
        if slot.is_some() {
            return Err(SessionError::ProfileOpen);
        }
        if let Some(folder) = folder.clone() {
            let installation = self
                .with_registry(|registry| Ok(registry.installation()?))
                .await?;
            blocking(move || Ok(Backups::in_folder(Path::new(&folder), &installation).prepare()?))
                .await?;
        }
        self.with_registry(move |registry| Ok(registry.set_backup_folder(folder.as_deref())?))
            .await?;
        drop(slot);
        tracing::info!("dossier des sauvegardes changé");
        Ok(())
    }

    pub(crate) async fn second_place(&self) -> Result<Option<SecondPlace>, SessionError> {
        self.with_registry(|registry| {
            let installation = registry.installation()?;
            Ok(registry.backup_folder()?.map(|folder| SecondPlace {
                folder,
                installation,
            }))
        })
        .await
    }

    fn today(&self) -> Date {
        paris_time(self.clock.now()).date()
    }
}

fn save_all(data_dir: &Path, second: Option<&SecondPlace>, day: Date) -> Result<(), SessionError> {
    let local = Backups::local(data_dir);
    if local.save(data_dir, day)? {
        tracing::info!("bases sauvegardées sur le PC");
    }
    if let Some(outside) = second.and_then(SecondPlace::backups)
        && outside.copy_from(&local, day)?
    {
        tracing::info!("sauvegarde recopiée dans le dossier choisi");
    }
    Ok(())
}

fn describe(
    data_dir: &Path,
    second: Option<SecondPlace>,
    profiles: &[Profile],
    today: Date,
) -> Result<BackupStatusDto, SessionError> {
    let local = Backups::local(data_dir);
    let last_local = local.last_day(today)?;
    let mut not_saved = Vec::new();
    for profile in profiles {
        // Un profil sans aucune copie est neuf : il sera dans la prochaine.
        let last = local
            .days_of(&profile.id)?
            .into_iter()
            .find(|day| *day <= today);
        if last.is_some() && last < last_local {
            not_saved.push(profile.display_name.as_str().to_owned());
        }
    }
    let outside = second.as_ref().and_then(SecondPlace::backups);
    let last_in_folder = outside.as_ref().and_then(|outside| {
        outside.last_day(today).unwrap_or_else(|error| {
            tracing::warn!(%error, "dossier des sauvegardes illisible");
            None
        })
    });
    Ok(BackupStatusDto {
        last_local: last_local.map(|day| day.to_string()),
        not_saved,
        folder_available: outside.is_some(),
        last_in_folder: last_in_folder.map(|day| day.to_string()),
        folder: second.map(|second| second.folder),
    })
}

fn pick(system: &dyn FolderSystem) -> Result<Option<String>, SessionError> {
    let Some(picked) = system.pick()? else {
        return Ok(None);
    };
    let resolved = system.resolve(&picked)?;
    writable_place(&resolved, &system.protected())
        .map(Some)
        .ok_or(SessionError::BackupFolderRefused)
}

/// Chemin ordinaire de `resolved`, sur un disque du PC et hors des dossiers de `protected`. Un disque
/// entier convient, contrairement aux dossiers que NEXUS lit : c'est le cas d'une clé USB.
fn writable_place(resolved: &Path, protected: &[PathBuf]) -> Option<String> {
    let path = ordinary(resolved)?;
    let mut start = path.chars();
    let on_a_disk = start
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic())
        && start.as_str().starts_with(r":\");
    let is_protected = protected
        .iter()
        .filter_map(|folder| ordinary(folder))
        .any(|folder| covers(&folder, &path));
    let is_backup_folder = path
        .split('\\')
        .any(|name| name.eq_ignore_ascii_case(BACKUP_FOLDER_NAME));
    (on_a_disk && !is_protected && !is_backup_folder).then_some(path)
}
