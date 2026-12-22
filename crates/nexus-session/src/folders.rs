//! Dossiers que le profil ouvre à NEXUS dans ses réglages (ADR-0018). L'interface n'envoie jamais
//! de chemin : le dossier vient de la fenêtre du système, ouverte par le cœur.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::SignedDuration;
use nexus_agent::SecretString;
use nexus_storage::{AllowedFolder, ProfileStore};

use crate::core::{AppCore, Session, blocking, with_store};
use crate::error::SessionError;
use crate::folder_filter::{accepted, covers};
use crate::ipc::AllowedFolderDto;

/// Temps laissé pour choisir un dossier : au-delà, le PIN saisi avant ne prouve plus qui choisit.
const CHOICE_TTL: SignedDuration = SignedDuration::from_mins(5);

/// Nombre maximal de dossiers d'un profil : la liste tient sur une page.
const MAX_FOLDERS: usize = 20;

/// Le système n'a pas ouvert sa fenêtre, ou n'a pas pu lire le dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("dossier inaccessible")]
pub struct FolderSystemError;

/// Dossiers du PC. Tous les appels bloquent.
pub trait FolderSystem: Send + Sync {
    /// Demande un dossier à l'utilisateur ; rien s'il ferme la fenêtre.
    ///
    /// # Errors
    ///
    /// [`FolderSystemError`] si la réponse n'est pas un dossier du PC.
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError>;

    /// Chemin réel de `path`, raccourcis suivis.
    ///
    /// # Errors
    ///
    /// [`FolderSystemError`] si ce n'est pas un dossier lisible.
    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError>;

    /// Dossiers où NEXUS ne travaille jamais, déjà résolus.
    fn protected(&self) -> Vec<PathBuf>;
}

impl AppCore {
    /// Dossiers autorisés par le profil ouvert.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn allowed_folders(
        &self,
        system: Arc<dyn FolderSystem>,
    ) -> Result<Vec<AllowedFolderDto>, SessionError> {
        let session = self.active().await?;
        described(session, system).await
    }

    /// Vérifie le PIN, demande un dossier à l'utilisateur et l'autorise, à la place de ses
    /// sous-dossiers déjà autorisés. Rend rien s'il n'en
    /// choisit pas.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé, [`SessionError::TooManyFolders`], [`SessionError::FolderRefused`],
    /// [`SessionError::FolderAlreadyAllowed`], [`SessionError::FolderChoiceExpired`], système ou stockage en échec ;
    /// [`SessionError::NoActiveProfile`] si le profil se verrouille pendant le choix.
    pub async fn add_folder(
        &self,
        system: Arc<dyn FolderSystem>,
        pin: Option<SecretString>,
    ) -> Result<Option<Vec<AllowedFolderDto>>, SessionError> {
        // Une seule fenêtre de choix à la fois.
        let _choosing = self.folder_choice.lock().await;
        let session = self.active().await?;
        let proof = self.unlock_again(&session.profile, pin).await?;
        let proved_at = self.clock.now();
        with_store(Arc::clone(&session), |store| {
            check_room(&store.allowed_folders()?)
        })
        .await?;
        let picker = Arc::clone(&system);
        let Some(path) = blocking(move || pick_accepted(picker.as_ref())).await? else {
            return Ok(None);
        };
        let now = self.clock.now();
        if now.duration_since(proved_at) > CHOICE_TTL {
            return Err(SessionError::FolderChoiceExpired);
        }
        with_store(Arc::clone(&session), move |store| {
            let folders = store.allowed_folders()?;
            if folders.iter().any(|folder| covers(&folder.path, &path)) {
                return Err(SessionError::FolderAlreadyAllowed);
            }
            // Gardés, ces sous-dossiers resteraient ouverts par leur parent après leur retrait.
            let (absorbed, kept): (Vec<_>, Vec<_>) = folders
                .into_iter()
                .partition(|folder| covers(&path, &folder.path));
            check_room(&kept)?;
            let absorbed: Vec<i64> = absorbed.iter().map(|folder| folder.id).collect();
            Ok(store.allow_folder(&proof, &path, &absorbed, now)?)
        })
        .await?;
        tracing::info!("dossier autorisé");
        described(session, system).await.map(Some)
    }

    /// Retire le dossier `id`, PIN redemandé ; sans effet s'il l'est déjà.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé, ou stockage en échec.
    pub async fn remove_folder(
        &self,
        system: Arc<dyn FolderSystem>,
        pin: Option<SecretString>,
        id: i64,
    ) -> Result<Vec<AllowedFolderDto>, SessionError> {
        let session = self.active().await?;
        let proof = self.unlock_again(&session.profile, pin).await?;
        with_store(Arc::clone(&session), move |store| {
            Ok(store.forbid_folder(&proof, id)?)
        })
        .await?;
        tracing::info!("dossier retiré");
        described(session, system).await
    }
}

const fn check_room(folders: &[AllowedFolder]) -> Result<(), SessionError> {
    if folders.len() >= MAX_FOLDERS {
        return Err(SessionError::TooManyFolders);
    }
    Ok(())
}

fn pick_accepted(system: &dyn FolderSystem) -> Result<Option<String>, SessionError> {
    let Some(picked) = system.pick()? else {
        return Ok(None);
    };
    let resolved = system.resolve(&picked)?;
    accepted(&resolved, &system.protected())
        .map(Some)
        .ok_or(SessionError::FolderRefused)
}

/// Liste des dossiers. Le disque est lu hors du verrou de la base : il peut être lent ou absent.
async fn described(
    session: Arc<Session>,
    system: Arc<dyn FolderSystem>,
) -> Result<Vec<AllowedFolderDto>, SessionError> {
    let folders = with_store(session, |store: &mut ProfileStore| {
        Ok(store.allowed_folders()?)
    })
    .await?;
    blocking(move || {
        let protected = system.protected();
        let described = folders.into_iter().map(|folder| AllowedFolderDto {
            available: is_unchanged(system.as_ref(), &protected, &folder.path),
            id: folder.id,
            path: folder.path,
        });
        Ok(described.collect())
    })
    .await
}

/// Vrai si `path` mène toujours au dossier choisi : remplacé par un raccourci, il ne vaut plus.
pub(crate) fn is_unchanged(system: &dyn FolderSystem, protected: &[PathBuf], path: &str) -> bool {
    match system.resolve(Path::new(path)) {
        Ok(resolved) => accepted(&resolved, protected)
            .is_some_and(|resolved| covers(path, &resolved) && covers(&resolved, path)),
        // La cause est journalisée par le système ; l'écran montre le dossier indisponible.
        Err(FolderSystemError) => false,
    }
}
