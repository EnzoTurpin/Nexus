//! Applications que NEXUS peut ouvrir (ADR-0017) : toutes celles que le filtre propose, sauf
//! celles que le profil bloque dans ses réglages.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use nexus_agent::{AppLauncher, CancellationToken, LaunchError, OpenableApp, SecretString};
use nexus_storage::{BlockedApp, ProfileStore};

use crate::app_filter::is_offered;
use crate::core::{AppCore, blocking, with_store};
use crate::error::SessionError;
use crate::ipc::ApplicationDto;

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

impl InstalledApp {
    /// Ce que l'application ouvre, en court : le fichier du programme, ou le service d'un lien
    /// (`steam`). Rien pour une application du Store ou un dossier de Windows.
    pub(crate) fn program(&self) -> Option<String> {
        let AppSource::Shortcut { target, .. } = &self.source else {
            return None;
        };
        if target.starts_with("::") {
            return None;
        }
        if let Some((service, _)) = target.split_once("://") {
            return Some(service.to_owned());
        }
        target.rsplit('\\').next().map(str::to_owned)
    }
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

    /// Ouvre `app`, telle qu'elle vient d'être lue ; l'appel bloque. `cancel` est relu juste avant
    /// le lancement.
    ///
    /// # Errors
    ///
    /// [`LaunchError`] si l'application a changé ou n'a pas été lancée.
    fn open(&self, app: &InstalledApp, cancel: &CancellationToken) -> Result<(), LaunchError>;
}

/// Lanceur donné à l'agent : il ne voit que les applications que le filtre propose.
#[must_use]
pub fn app_launcher(catalog: Arc<dyn AppCatalog>) -> Arc<dyn AppLauncher> {
    Arc::new(FilteredLauncher(catalog))
}

struct FilteredLauncher(Arc<dyn AppCatalog>);

impl FilteredLauncher {
    fn offered(&self) -> Result<Offered, LaunchError> {
        offered_apps(self.0.as_ref()).map_err(|AppCatalogError| LaunchError::Unavailable)
    }
}

impl AppLauncher for FilteredLauncher {
    fn openable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        Ok(self.offered()?.values().map(openable).collect())
    }

    fn open(&self, app: &OpenableApp, cancel: &CancellationToken) -> Result<(), LaunchError> {
        let mut offered = self.offered()?;
        let installed = offered.remove(&app.id).ok_or(LaunchError::NotFound)?;
        if openable(&installed) != *app {
            return Err(LaunchError::NotFound);
        }
        self.0.open(&installed, cancel)
    }
}

fn openable(app: &InstalledApp) -> OpenableApp {
    OpenableApp {
        id: app.id.clone(),
        name: app.name.clone(),
        opens: opens(app),
    }
}

/// Ce que l'application ouvre, montré à l'utilisateur et à Claude avec son nom.
fn opens(app: &InstalledApp) -> String {
    let AppSource::Shortcut {
        target,
        has_arguments,
    } = &app.source
    else {
        return "Store".to_owned();
    };
    if target.starts_with("steam:") {
        return "jeu Steam".to_owned();
    }
    if target.starts_with("com.epicgames.") {
        return "jeu Epic".to_owned();
    }
    match app.program() {
        Some(program) if *has_arguments => format!("{program}, avec des options"),
        Some(program) => program,
        None => "Windows".to_owned(),
    }
}

impl AppCore {
    /// Applications que NEXUS peut ouvrir, et celles que le profil ouvert bloque, même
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
        let offered = blocking(move || Ok(offered_apps(catalog.as_ref())?)).await?;
        with_store(session, move |store| describe(store, &offered)).await
    }

    /// Remplace les applications bloquées du profil ouvert, PIN redemandé. Les identifiants
    /// doivent être proposés ou déjà bloqués ; le nom gardé est celui que donne le système, pas
    /// l'interface. Ces contrôles précèdent celui du PIN : une liste refusée ne coûte pas d'essai.
    ///
    /// # Errors
    ///
    /// [`SessionError::UnknownApplication`], PIN refusé ou verrouillé, système ou stockage en
    /// échec.
    pub async fn set_blocked_applications(
        &self,
        catalog: Arc<dyn AppCatalog>,
        pin: Option<SecretString>,
        ids: Vec<String>,
    ) -> Result<Vec<ApplicationDto>, SessionError> {
        let session = self.active().await?;
        let ids: BTreeSet<String> = ids.into_iter().collect();
        let offered = blocking(move || Ok(offered_apps(catalog.as_ref())?)).await?;
        let known = offered.clone();
        let chosen = with_store(Arc::clone(&session), move |store| {
            choose(ids, known, store.blocked_apps()?)
        })
        .await?;
        let proof = self.unlock_again(&session.profile, pin).await?;
        let now = self.clock.now();
        let count = chosen.len();
        let described = with_store(session, move |store| {
            store.replace_blocked_apps(&proof, &chosen, now)?;
            describe(store, &offered)
        })
        .await?;
        tracing::info!(count, "applications bloquées changées");
        Ok(described)
    }
}

/// Applications proposées, par identifiant.
type Offered = BTreeMap<String, InstalledApp>;

fn offered_apps(catalog: &dyn AppCatalog) -> Result<Offered, AppCatalogError> {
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

/// Retrouve chaque identifiant choisi parmi les applications proposées, ou déjà bloquées.
fn choose(
    ids: BTreeSet<String>,
    offered: Offered,
    blocked: Vec<BlockedApp>,
) -> Result<Vec<BlockedApp>, SessionError> {
    let mut names: BTreeMap<String, String> =
        blocked.into_iter().map(|app| (app.id, app.name)).collect();
    names.extend(offered.into_iter().map(|(id, app)| (id, app.name)));
    ids.into_iter()
        .map(|id| match names.remove(&id) {
            Some(name) => Ok(BlockedApp { id, name }),
            None => Err(SessionError::UnknownApplication),
        })
        .collect()
}

fn describe(store: &ProfileStore, offered: &Offered) -> Result<Vec<ApplicationDto>, SessionError> {
    let blocked = store.blocked_apps()?;
    let blocked_ids: BTreeSet<&str> = blocked.iter().map(|app| app.id.as_str()).collect();
    let mut apps: Vec<ApplicationDto> = offered
        .values()
        .map(|app| ApplicationDto::offered(app, blocked_ids.contains(app.id.as_str())))
        .collect();
    let missing = blocked
        .iter()
        .filter(|app| !offered.contains_key(&app.id))
        .map(ApplicationDto::unavailable);
    apps.extend(missing);
    Ok(apps)
}
