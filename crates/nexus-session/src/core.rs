//! État de l'application : registre des profils, coffre de la clé et session du profil actif.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use nexus_agent::confirmation::Confirmer;
use nexus_agent::{Agent, AgentError, CancellationToken, SecretString, TurnSettings};
use nexus_core::{Clock, ProfileId};
use nexus_storage::{PinCheck, ProfileRegistry, ProfileStore, UnlockedProfile};
use secrecy::ExposeSecret;
use tokio::sync::watch;

use crate::broker::{CONFIRMATION_TTL, ConfirmationBroker};
use crate::error::SessionError;
use crate::vault::KeyVault;

/// Fabrique de l'agent d'une session : l'API réelle en production, un faux serveur en test.
pub type AgentFactory = Arc<
    dyn Fn(
            &SecretString,
            Arc<Mutex<ProfileStore>>,
            Arc<dyn Clock>,
            Arc<dyn Confirmer>,
            watch::Receiver<TurnSettings>,
        ) -> Result<Agent, AgentError>
        + Send
        + Sync,
>;

/// État partagé par toutes les commandes de l'application.
pub struct AppCore {
    pub(crate) registry: Arc<Mutex<ProfileRegistry>>,
    pub(crate) vault: Arc<KeyVault>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) data_dir: PathBuf,
    pub(crate) session: tokio::sync::Mutex<Option<Arc<Session>>>,
    pub(crate) agent_factory: AgentFactory,
}

/// Session du profil déverrouillé (ADR-0007 : un seul à la fois).
pub(crate) struct Session {
    pub(crate) profile: ProfileId,
    pub(crate) store: Arc<Mutex<ProfileStore>>,
    /// Réglages que l'agent relit avant chaque requête ; il ne permet plus rien sans eux.
    pub(crate) settings: watch::Sender<TurnSettings>,
    /// Agent créé au premier envoi ; son verrou garantit un seul tour à la fois.
    pub(crate) agent: Arc<tokio::sync::Mutex<Option<Agent>>>,
    /// Jeton du tour en cours, pour l'annulation et l'arrêt d'urgence.
    pub(crate) turn: Mutex<Option<CancellationToken>>,
    pub(crate) broker: Arc<ConfirmationBroker>,
    pub(crate) closed: AtomicBool,
}

impl AppCore {
    /// Ouvre le registre des profils dans `data_dir`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si le registre ne s'ouvre pas.
    pub fn open(
        data_dir: &Path,
        vault: KeyVault,
        clock: Arc<dyn Clock>,
        agent_factory: AgentFactory,
    ) -> Result<Self, SessionError> {
        let registry = ProfileRegistry::open(data_dir)?;
        Ok(Self {
            registry: Arc::new(Mutex::new(registry)),
            vault: Arc::new(vault),
            clock,
            data_dir: data_dir.to_owned(),
            session: tokio::sync::Mutex::new(None),
            agent_factory,
        })
    }

    /// Fabrique de l'agent qui parle à l'API réelle.
    #[must_use]
    pub fn real_agents() -> AgentFactory {
        Arc::new(|key, store, clock, confirmer, settings| {
            Agent::new(key, store, clock, confirmer, settings)
        })
    }

    /// Session active, s'il y en a une.
    pub(crate) async fn active(&self) -> Result<Arc<Session>, SessionError> {
        self.session
            .lock()
            .await
            .clone()
            .ok_or(SessionError::NoActiveProfile)
    }

    /// Exécute `operation` sur le registre, hors du fil asynchrone : le hachage du PIN bloque.
    pub(crate) async fn with_registry<T, F>(&self, operation: F) -> Result<T, SessionError>
    where
        T: Send + 'static,
        F: FnOnce(&mut ProfileRegistry) -> Result<T, SessionError> + Send + 'static,
    {
        let registry = Arc::clone(&self.registry);
        blocking(move || operation(&mut *lock(&registry)?)).await
    }

    /// Redemande le PIN de `id` : la preuve rendue autorise les opérations protégées.
    pub(crate) async fn unlock_again(
        &self,
        id: &ProfileId,
        pin: Option<SecretString>,
    ) -> Result<UnlockedProfile, SessionError> {
        let id = id.clone();
        let now = self.clock.now();
        let check = self
            .with_registry(move |registry| {
                let pin = pin.as_ref().map_or("", ExposeSecret::expose_secret);
                Ok(registry.verify_pin(&id, pin, now)?)
            })
            .await?;
        match check {
            PinCheck::Unlocked(unlocked) => Ok(unlocked),
            PinCheck::Rejected => Err(SessionError::PinRejected),
            PinCheck::LockedFor(retry_after) => Err(SessionError::PinLocked { retry_after }),
        }
    }

    /// Ferme la session active : le tour en cours est annulé et attendu, puis l'agent détruit.
    pub(crate) async fn close_session(&self) -> Result<(), SessionError> {
        let session = self.session.lock().await.take();
        if let Some(session) = session {
            session.close().await?;
        }
        Ok(())
    }
}

impl Session {
    pub(crate) fn new(profile: ProfileId, store: ProfileStore, settings: TurnSettings) -> Self {
        Self {
            profile,
            store: Arc::new(Mutex::new(store)),
            settings: watch::channel(settings).0,
            agent: Arc::new(tokio::sync::Mutex::new(None)),
            turn: Mutex::new(None),
            broker: Arc::new(ConfirmationBroker::new(CONFIRMATION_TTL)),
            closed: AtomicBool::new(false),
        }
    }

    /// Annule le tour en cours, s'il y en a un, et dit s'il y en avait un.
    pub(crate) fn cancel_turn(&self) -> Result<bool, SessionError> {
        let turn = lock(&self.turn)?;
        if let Some(token) = turn.as_ref() {
            token.cancel();
            return Ok(true);
        }
        Ok(false)
    }

    /// Attend la fin du tour en cours et détruit l'agent : le suivant sera recréé, avec une
    /// nouvelle clé ou de nouveaux réglages.
    pub(crate) async fn drop_agent(&self) {
        *self.agent.lock().await = None;
    }

    async fn close(&self) -> Result<(), SessionError> {
        self.closed.store(true, Ordering::SeqCst);
        self.cancel_turn()?;
        self.drop_agent().await;
        Ok(())
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

/// Exécute `operation` sur un fil dédié.
pub(crate) async fn blocking<T, F>(operation: F) -> Result<T, SessionError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, SessionError> + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|_| SessionError::Internal)?
}

/// Verrou de `mutex` ; un verrou empoisonné par une panique rend l'état indisponible.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, SessionError> {
    mutex.lock().map_err(|_| SessionError::Internal)
}
