//! Applications que le profil autorise NEXUS à ouvrir (ADR-0017), choisies dans ses réglages.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use nexus_agent::SecretString;
use nexus_storage::{AllowedApp, ProfileStore};

use crate::app_filter::is_offered;
use crate::core::{AppCore, blocking, with_store};
use crate::error::SessionError;
use crate::ipc::ApplicationDto;

/// Nombre maximal d'applications autorisées par profil : leurs noms seront donnés au modèle.
pub const MAX_ALLOWED_APPS: usize = 100;

/// Application installée, telle que le système la décrit.
#[derive(Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// Identifiant stable de l'application pour le système.
    pub id: String,
    pub name: String,
    pub source: AppSource,
}

/// Origine d'une application installée.
#[derive(Clone, PartialEq, Eq)]
pub enum AppSource {
    /// Raccourci : ce qu'il ouvre, et s'il lui passe ses propres arguments.
    Shortcut { target: String, has_arguments: bool },
    /// Application empaquetée (Store), avec le nom de famille de son paquet.
    Package { family: String },
}

/// Le système a refusé de donner la liste des applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("liste des applications indisponible")]
pub struct AppCatalogError;

/// Applications installées sur le PC.
pub trait AppCatalog: Send + Sync {
    /// Lit la liste ; l'appel bloque.
    ///
    /// # Errors
    ///
    /// [`AppCatalogError`] si le système refuse la lecture.
    fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError>;
}

impl AppCore {
    /// Applications que le profil ouvert peut autoriser, et celles qu'il autorise déjà, même
    /// désinstallées depuis.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, [`SessionError::AppCatalog`]
    /// si le système refuse la liste, ou stockage en échec.
    pub async fn applications(
        &self,
        catalog: Arc<dyn AppCatalog>,
    ) -> Result<Vec<ApplicationDto>, SessionError> {
        let session = self.active().await?;
        let offered = blocking(move || offered_apps(catalog.as_ref())).await?;
        with_store(session, move |store| describe(store, &offered)).await
    }

    /// Remplace les applications autorisées du profil ouvert, PIN redemandé. Les identifiants
    /// doivent être proposés ou déjà autorisés ; le nom gardé est celui que donne le système, pas
    /// l'interface. Ces contrôles précèdent celui du PIN : une liste refusée ne coûte pas d'essai.
    ///
    /// # Errors
    ///
    /// [`SessionError::UnknownApplication`] ou [`SessionError::TooManyApplications`], PIN refusé
    /// ou verrouillé, système ou stockage en échec.
    pub async fn set_allowed_applications(
        &self,
        catalog: Arc<dyn AppCatalog>,
        pin: Option<SecretString>,
        ids: Vec<String>,
    ) -> Result<Vec<ApplicationDto>, SessionError> {
        let session = self.active().await?;
        let ids: BTreeSet<String> = ids.into_iter().collect();
        if ids.len() > MAX_ALLOWED_APPS {
            return Err(SessionError::TooManyApplications);
        }
        let offered = blocking(move || offered_apps(catalog.as_ref())).await?;
        let known = offered.clone();
        let chosen = with_store(Arc::clone(&session), move |store| {
            choose(ids, known, store.allowed_apps()?)
        })
        .await?;
        let proof = self.unlock_again(&session.profile, pin).await?;
        let now = self.clock.now();
        let count = chosen.len();
        let described = with_store(session, move |store| {
            store.replace_allowed_apps(&proof, &chosen, now)?;
            describe(store, &offered)
        })
        .await?;
        tracing::info!(count, "applications autorisées changées");
        Ok(described)
    }
}

/// Applications proposées, par identifiant.
type Offered = BTreeMap<String, InstalledApp>;

fn offered_apps(catalog: &dyn AppCatalog) -> Result<Offered, SessionError> {
    let mut offered = Offered::new();
    let mut refused = BTreeSet::new();
    for app in catalog.installed()? {
        if is_offered(&app) {
            offered.insert(app.id.clone(), app);
        } else {
            refused.insert(app.id);
        }
    }
    // Un identifiant partagé avec une entrée refusée pourrait ouvrir celle-ci.
    offered.retain(|id, _| !refused.contains(id));
    Ok(offered)
}

/// Retrouve chaque identifiant choisi parmi les applications proposées, ou déjà autorisées.
fn choose(
    ids: BTreeSet<String>,
    offered: Offered,
    allowed: Vec<AllowedApp>,
) -> Result<Vec<AllowedApp>, SessionError> {
    let mut names: BTreeMap<String, String> =
        allowed.into_iter().map(|app| (app.id, app.name)).collect();
    names.extend(offered.into_iter().map(|(id, app)| (id, app.name)));
    ids.into_iter()
        .map(|id| match names.remove(&id) {
            Some(name) => Ok(AllowedApp { id, name }),
            None => Err(SessionError::UnknownApplication),
        })
        .collect()
}

fn describe(store: &ProfileStore, offered: &Offered) -> Result<Vec<ApplicationDto>, SessionError> {
    let allowed = store.allowed_apps()?;
    let allowed_ids: BTreeSet<&str> = allowed.iter().map(|app| app.id.as_str()).collect();
    let mut apps: Vec<ApplicationDto> = offered
        .values()
        .map(|app| ApplicationDto::offered(app, allowed_ids.contains(app.id.as_str())))
        .collect();
    let missing = allowed
        .iter()
        .filter(|app| !offered.contains_key(&app.id))
        .map(ApplicationDto::unavailable);
    apps.extend(missing);
    Ok(apps)
}
