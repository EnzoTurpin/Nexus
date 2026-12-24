//! Sauvegarde quotidienne des bases (ADR-0024) : sur le PC, puis dans le dossier choisi dans les
//! paramètres généraux s'il est branché.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jiff::civil::Date;
use nexus_core::paris_time;
use nexus_storage::Backups;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::folder_filter::{covers, ordinary};
use crate::folders::FolderSystem;
use crate::ipc::BackupStatusDto;

const BETWEEN_CHECKS: Duration = Duration::from_secs(60 * 60);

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
        let folder = self.backup_folder().await?;
        let day = paris_time(self.clock.now()).date();
        let data_dir = self.data_dir.clone();
        blocking(move || save_all(&data_dir, folder.as_deref(), day)).await
    }

    /// Dernières sauvegardes et dossier choisi.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si le registre ou le dossier de données ne se lit pas.
    pub async fn backup_status(&self) -> Result<BackupStatusDto, SessionError> {
        let folder = self.backup_folder().await?;
        let data_dir = self.data_dir.clone();
        blocking(move || describe(&data_dir, folder)).await
    }

    /// Demande un dossier à l'utilisateur et y recopie la sauvegarde du jour. Rend rien s'il n'en
    /// choisit pas. Réservé à l'écran des profils, comme la clé d'API.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert, [`SessionError::BackupFolderRefused`] pour
    /// un dossier de Windows, de NEXUS ou du réseau, système ou stockage en échec.
    pub async fn choose_backup_folder(
        &self,
        system: Arc<dyn FolderSystem>,
    ) -> Result<Option<BackupStatusDto>, SessionError> {
        // Une seule fenêtre de choix à la fois.
        let _choosing = self.folder_choice.lock().await;
        self.check_no_profile_open().await?;
        let Some(folder) = blocking(move || pick(system.as_ref())).await? else {
            return Ok(None);
        };
        let ready = folder.clone();
        blocking(move || Ok(Backups::in_folder(Path::new(&ready)).prepare()?)).await?;
        self.set_backup_folder(Some(folder)).await?;
        self.back_up().await?;
        self.backup_status().await.map(Some)
    }

    /// Arrête la seconde copie. Ce qui est déjà sur le disque choisi y reste.
    ///
    /// # Errors
    ///
    /// [`SessionError::ProfileOpen`] si un profil est ouvert, ou stockage en échec.
    pub async fn forget_backup_folder(&self) -> Result<BackupStatusDto, SessionError> {
        self.check_no_profile_open().await?;
        self.set_backup_folder(None).await?;
        self.backup_status().await
    }

    async fn check_no_profile_open(&self) -> Result<(), SessionError> {
        if self.session.lock().await.is_some() {
            return Err(SessionError::ProfileOpen);
        }
        Ok(())
    }

    pub(crate) async fn backup_folder(&self) -> Result<Option<String>, SessionError> {
        self.with_registry(|registry| Ok(registry.backup_folder()?))
            .await
    }

    async fn set_backup_folder(&self, folder: Option<String>) -> Result<(), SessionError> {
        self.with_registry(move |registry| Ok(registry.set_backup_folder(folder.as_deref())?))
            .await?;
        tracing::info!("dossier des sauvegardes changé");
        Ok(())
    }
}

fn save_all(data_dir: &Path, folder: Option<&str>, day: Date) -> Result<(), SessionError> {
    let local = Backups::local(data_dir);
    if local.save(data_dir, day)? {
        tracing::info!("bases sauvegardées sur le PC");
    }
    let Some(folder) = folder else {
        return Ok(());
    };
    let outside = Backups::in_folder(Path::new(folder));
    if outside.is_reachable() && outside.copy_from(&local, day)? {
        tracing::info!("sauvegarde recopiée dans le dossier choisi");
    }
    Ok(())
}

fn describe(data_dir: &Path, folder: Option<String>) -> Result<BackupStatusDto, SessionError> {
    let outside = folder
        .as_deref()
        .map(|folder| Backups::in_folder(Path::new(folder)))
        .filter(Backups::is_reachable);
    let last_in_folder = outside.as_ref().and_then(|outside| match outside.days() {
        Ok(days) => last(&days),
        Err(error) => {
            tracing::warn!(%error, "dossier des sauvegardes illisible");
            None
        }
    });
    Ok(BackupStatusDto {
        last_local: last(&Backups::local(data_dir).days()?),
        folder_available: outside.is_some(),
        last_in_folder,
        folder,
    })
}

fn last(days: &[Date]) -> Option<String> {
    days.first().map(ToString::to_string)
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
    (on_a_disk && !is_protected).then_some(path)
}
