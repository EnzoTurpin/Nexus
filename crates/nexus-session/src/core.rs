//! État de l'application : registre des profils, coffre de la clé et session du profil actif.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard};

use nexus_agent::confirmation::Confirmer;
use nexus_agent::{Agent, AgentError, CancellationToken, Computer, SecretString, TurnSettings};
use nexus_core::{Clock, ProfileId};
use nexus_storage::{PinCheck, ProfileRegistry, ProfileStore, SpeechSettings, UnlockedProfile};
use secrecy::ExposeSecret;
use tokio::sync::watch;

use crate::broker::{CONFIRMATION_TTL, ConfirmationBroker, EventSink};
use crate::error::SessionError;
use crate::listening::ListeningDesk;
use crate::speech::SpeechDesk;
use crate::vault::KeyVault;
use crate::voice::Installation;
use crate::waking::WakeDesk;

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
    /// Tenu jusqu'à la vraie fin d'une écriture de la clé, même abandonnée : la suivante l'attend.
    pub(crate) key_writes: Arc<tokio::sync::Mutex<()>>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) data_dir: PathBuf,
    /// Session active ; son verrou est tenu pendant tout un changement de profil.
    pub(crate) session: tokio::sync::Mutex<Option<Arc<Session>>>,
    pub(crate) agent_factory: AgentFactory,
    /// Compteur des demandes de confirmation, commun aux sessions : une boîte restée affichée
    /// pour un profil ne peut pas répondre à la demande d'un autre.
    pub(crate) confirmation_ids: Arc<AtomicU32>,
    /// Pris par l'ordonnanceur et par chaque recopie de l'index des rappels : une sonnerie en
    /// cours n'est jamais effacée ni reprise à moitié. Pris après `session` partout, sauf par
    /// l'ordonnanceur, qui n'essaie alors `session` que sans attendre.
    pub(crate) alarm_lock: tokio::sync::Mutex<()>,
    /// Réveille l'ordonnanceur quand un rappel vient de changer.
    pub(crate) alarms_changed: tokio::sync::Notify,
    /// Une seule opération à la fois sur le démarrage avec Windows : l'activation d'office
    /// n'écrase pas un choix fait au même moment.
    pub(crate) autostart_lock: tokio::sync::Mutex<()>,
    /// Pris pendant le choix d'un dossier : une seule fenêtre de choix à la fois.
    pub(crate) folder_choice: tokio::sync::Mutex<()>,
    /// Une seule sauvegarde à la fois : deux passages écriraient dans le même dossier.
    pub(crate) backup_lock: tokio::sync::Mutex<()>,
    /// Téléchargement des modèles de voix, commun aux profils.
    pub(crate) voice_installation: Arc<Mutex<Installation>>,
    /// Numéros des écoutes, jamais réutilisés d'une session à l'autre.
    listening_ids: Arc<AtomicU64>,
    /// Notifications du système, branchées au lancement de l'ordonnanceur.
    pub(crate) notifier: std::sync::OnceLock<Arc<dyn crate::notice::Notifier>>,
}

/// Session du profil déverrouillé (ADR-0007 : un seul à la fois).
pub(crate) struct Session {
    pub(crate) profile: ProfileId,
    pub(crate) store: Arc<Mutex<ProfileStore>>,
    /// Réglages que l'agent relit avant chaque requête ; il ne permet plus rien sans eux.
    pub(crate) settings: watch::Sender<TurnSettings>,
    /// Agent créé au premier envoi ; son verrou garantit un seul tour à la fois.
    pub(crate) agent: Arc<tokio::sync::Mutex<Option<Agent>>>,
    /// Tour en cours et fermeture, sous un même verrou : un tour ne commence jamais sur une
    /// session fermée, et la fermeture annule toujours le tour commencé.
    pub(crate) turn: Mutex<TurnSlot>,
    pub(crate) broker: Arc<ConfirmationBroker>,
    /// Micro du profil, fermé avec la session (ADR-0020).
    pub(crate) listening: ListeningDesk,
    /// Lecture des réponses, tue avec la session.
    pub(crate) speech: Arc<SpeechDesk>,
    /// Attente de « Nexus », fermée avec la session.
    pub(crate) waking: WakeDesk,
}

#[derive(Default)]
pub(crate) struct TurnSlot {
    closed: bool,
    token: Option<CancellationToken>,
}

/// Tour commencé : à sa fin, même sur une erreur ou un abandon, le courtier est débranché et
/// le jeton retiré.
pub(crate) struct TurnGuard<'a> {
    session: &'a Session,
    pub(crate) cancel: CancellationToken,
}

impl Drop for TurnGuard<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.session.broker.detach() {
            tracing::warn!(%error, "courtier de confirmation non débranché");
        }
        match lock(&self.session.turn) {
            Ok(mut slot) => slot.token = None,
            Err(error) => tracing::warn!(%error, "fin du tour non enregistrée"),
        }
    }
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
            key_writes: Arc::default(),
            clock,
            data_dir: data_dir.to_owned(),
            session: tokio::sync::Mutex::new(None),
            agent_factory,
            confirmation_ids: Arc::new(AtomicU32::new(0)),
            alarm_lock: tokio::sync::Mutex::new(()),
            alarms_changed: tokio::sync::Notify::new(),
            autostart_lock: tokio::sync::Mutex::new(()),
            folder_choice: tokio::sync::Mutex::new(()),
            backup_lock: tokio::sync::Mutex::new(()),
            voice_installation: Arc::default(),
            listening_ids: Arc::default(),
            notifier: std::sync::OnceLock::new(),
        })
    }

    /// Fabrique de l'agent qui parle à l'API réelle et agit sur `computer`.
    #[must_use]
    pub fn real_agents(computer: Computer) -> AgentFactory {
        Arc::new(move |key, store, clock, confirmer, settings| {
            Agent::new(key, store, clock, confirmer, settings, &computer)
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
        let mut slot = self.session.lock().await;
        if let Some(session) = slot.take() {
            self.close_and_sync(&session).await?;
        }
        Ok(())
    }

    pub(crate) fn new_session(
        &self,
        profile: ProfileId,
        store: ProfileStore,
        settings: TurnSettings,
        speech: SpeechSettings,
    ) -> Session {
        let broker = ConfirmationBroker::new(CONFIRMATION_TTL, Arc::clone(&self.confirmation_ids));
        Session {
            profile,
            store: Arc::new(Mutex::new(store)),
            settings: watch::channel(settings).0,
            agent: Arc::new(tokio::sync::Mutex::new(None)),
            turn: Mutex::new(TurnSlot::default()),
            broker: Arc::new(broker),
            listening: ListeningDesk::new(Arc::clone(&self.listening_ids)),
            speech: SpeechDesk::new(speech),
            waking: WakeDesk::default(),
        }
    }
}

impl Session {
    /// Commence un tour : pose son jeton et branche `sink` sur le courtier.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] si la session vient d'être fermée.
    pub(crate) fn begin_turn(&self, sink: EventSink) -> Result<TurnGuard<'_>, SessionError> {
        let cancel = CancellationToken::new();
        {
            let mut slot = lock(&self.turn)?;
            if slot.closed {
                return Err(SessionError::NoActiveProfile);
            }
            slot.token = Some(cancel.clone());
        }
        let guard = TurnGuard {
            session: self,
            cancel,
        };
        self.broker.attach(sink)?;
        Ok(guard)
    }

    /// Vrai une fois la session fermée par un verrouillage ou un changement de profil.
    pub(crate) fn is_closed(&self) -> Result<bool, SessionError> {
        Ok(lock(&self.turn)?.closed)
    }

    /// Vrai pendant un tour.
    pub(crate) fn is_answering(&self) -> Result<bool, SessionError> {
        Ok(lock(&self.turn)?.token.is_some())
    }

    /// Annule le tour en cours, s'il y en a un, et dit s'il y en avait un.
    pub(crate) fn cancel_turn(&self) -> Result<bool, SessionError> {
        let slot = lock(&self.turn)?;
        if let Some(token) = slot.token.as_ref() {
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

    /// Ferme la session : plus aucun tour ne commence, le tour en cours est annulé et perd tous
    /// ses droits, puis il est attendu.
    pub(crate) async fn close(&self) -> Result<(), SessionError> {
        // Le micro d'abord : un profil verrouillé n'est jamais écouté.
        let waking = self.waking.close();
        let microphone = self.listening.close();
        let loudspeaker = self.speech.close();
        {
            let mut slot = lock(&self.turn)?;
            slot.closed = true;
            if let Some(token) = slot.token.as_ref() {
                token.cancel();
            }
        }
        self.settings.send_replace(TurnSettings::closed());
        self.drop_agent().await;
        // Rendu en dernier : un micro en panne n'empêche pas de fermer le reste.
        waking.and(microphone).and(loudspeaker)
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
        .map_err(|error| {
            tracing::error!(cancelled = error.is_cancelled(), "tâche de fond en échec");
            SessionError::Internal
        })?
}

/// Travaille sur la base de `session`, si elle est encore ouverte.
pub(crate) async fn with_store<T: Send + 'static>(
    session: Arc<Session>,
    work: impl FnOnce(&mut ProfileStore) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    blocking(move || {
        let mut store = lock(&session.store)?;
        // Un verrouillage a pu fermer la session depuis qu'elle a été prise.
        if session.is_closed()? {
            return Err(SessionError::NoActiveProfile);
        }
        work(&mut store)
    })
    .await
}

/// Verrou de `mutex` ; un verrou empoisonné par une panique rend l'état indisponible.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, SessionError> {
    mutex.lock().map_err(|_poisoned| {
        tracing::error!("verrou empoisonné par une panique");
        SessionError::Internal
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::test_support::unlocked_harness;

    #[tokio::test]
    async fn should_refuse_turn_when_session_closed() {
        // Arrange
        let harness = unlocked_harness().await;
        let session = harness.core.active().await.expect("session");
        session.close().await.expect("session fermée");

        // Act
        let turn = session.begin_turn(Arc::new(|_event| {}));

        // Assert
        assert!(matches!(turn, Err(crate::SessionError::NoActiveProfile)));
    }

    #[tokio::test]
    async fn should_withdraw_every_right_when_session_closed() {
        // Arrange
        let harness = unlocked_harness().await;
        let session = harness.core.active().await.expect("session");

        // Act
        session.close().await.expect("session fermée");

        // Assert
        let settings = *session.settings.borrow();
        assert_eq!(settings, nexus_agent::TurnSettings::closed());
    }

    #[tokio::test]
    async fn should_cancel_running_turn_when_session_closed() {
        // Arrange
        let harness = unlocked_harness().await;
        let session = harness.core.active().await.expect("session");
        let turn = session
            .begin_turn(Arc::new(|_event| {}))
            .expect("tour commencé");
        let cancel = turn.cancel.clone();
        drop(turn);
        let turn = session
            .begin_turn(Arc::new(|_event| {}))
            .expect("tour commencé");

        // Act
        session.close().await.expect("session fermée");

        // Assert
        assert!(turn.cancel.is_cancelled() && !cancel.is_cancelled());
    }

    #[tokio::test]
    async fn should_report_no_turn_when_previous_turn_ended() {
        // Arrange
        let harness = unlocked_harness().await;
        let session = harness.core.active().await.expect("session");
        drop(
            session
                .begin_turn(Arc::new(|_event| {}))
                .expect("tour commencé"),
        );

        // Act
        let cancelled = session.cancel_turn();

        // Assert
        assert!(!cancelled.expect("annulation traitée"));
    }

    #[tokio::test]
    async fn should_number_confirmations_across_sessions_when_profile_unlocked_again() {
        // Arrange
        let harness = unlocked_harness().await;
        let first = harness.core.active().await.expect("session");
        harness
            .core
            .lock_profile()
            .await
            .expect("profil verrouillé");
        harness
            .core
            .unlock_profile("melvyn", crate::test_support::pin())
            .await
            .expect("profil déverrouillé");
        let second = harness.core.active().await.expect("session");

        // Act
        let shared = Arc::ptr_eq(&harness.core.confirmation_ids, &first.broker.ids())
            && Arc::ptr_eq(&harness.core.confirmation_ids, &second.broker.ids());

        // Assert
        assert!(shared);
    }
}
