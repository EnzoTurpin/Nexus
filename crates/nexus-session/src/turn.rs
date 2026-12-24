//! Tours de conversation : envoi, annulation, arrêt d'urgence et réponses aux confirmations.

use std::sync::Arc;

use nexus_agent::{Agent, CancellationToken, RoutineRequest, TurnEvent, TurnOutcome};
use nexus_storage::RoutineId;
use tokio::sync::OwnedMutexGuard;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::broker::EventSink;
use crate::core::{AppCore, Session, blocking, with_store};
use crate::error::SessionError;
use crate::ipc::{TurnEventDto, TurnOutcomeDto};

/// Longueur maximale d'un message, vérifiée avant tout appel à l'API.
pub const MAX_MESSAGE_CHARS: usize = 100_000;

/// Ce qui est demandé à NEXUS.
#[derive(Clone, Copy)]
pub(crate) enum Asked<'a> {
    Message(&'a str),
    Routine(RoutineId),
}

/// Demande prête à être menée.
enum Work<'a> {
    Message(&'a str),
    Routine(RoutineRequest),
}

type AgentSlot = OwnedMutexGuard<Option<Agent>>;

impl AppCore {
    /// Envoie `text` à l'agent du profil actif et relaie les événements du tour à `sink`, dans
    /// l'ordre où ils se produisent.
    ///
    /// # Errors
    ///
    /// Pas de profil actif, tour déjà en cours, message trop long, clé absente, ou erreur de
    /// l'agent (budget, API, stockage).
    pub async fn send_message(
        &self,
        text: &str,
        sink: EventSink,
    ) -> Result<TurnOutcomeDto, SessionError> {
        // Un nouveau message rend la lecture précédente inutile.
        let session = self.active().await?;
        session.speech.silence()?;
        self.run_message(&session, text, sink).await
    }

    /// Envoie `text` dans `session`, et nulle part ailleurs : un autre profil a pu s'ouvrir depuis.
    pub(crate) async fn run_message(
        &self,
        session: &Arc<Session>,
        text: &str,
        sink: EventSink,
    ) -> Result<TurnOutcomeDto, SessionError> {
        if text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(SessionError::MessageTooLong);
        }
        self.lead(session, Asked::Message(text), sink).await
    }

    /// Mène un tour de `session` et relaie ses événements.
    pub(crate) async fn lead(
        &self,
        session: &Arc<Session>,
        asked: Asked<'_>,
        sink: EventSink,
    ) -> Result<TurnOutcomeDto, SessionError> {
        let mut agent = take_agent(session)?;
        let (confirmations, confirmation_events) = unbounded_channel();
        let turn = session.begin_turn(Arc::new(move |event| {
            if confirmations.send(event).is_err() {
                tracing::debug!("événement de confirmation après la fin du relais");
            }
        }))?;
        let Some(agent) = self.ready_agent(session, &mut agent, &turn.cancel).await? else {
            return Ok(TurnOutcome::Cancelled.into());
        };
        // En dernier : sans clé, l'échéance attend.
        let work = self.claim(session, asked).await?;
        let relayed = Relayed {
            sink: &sink,
            alarms_changed: &self.alarms_changed,
        };
        let outcome = run_turn(agent, &work, relayed, confirmation_events, &turn.cancel).await;
        // Un outil a pu programmer ou annuler un rappel, même dans un tour qui a échoué ensuite.
        self.sync_alarms(session).await;
        if let Asked::Routine(id) = asked {
            self.announce_routine(session, id, &outcome).await;
        }
        Ok(outcome?.into())
    }

    /// Prend l'échéance d'une routine, une fois le tour réservé : un tour déjà en cours la laisse en
    /// attente.
    async fn claim<'a>(
        &self,
        session: &Arc<Session>,
        asked: Asked<'a>,
    ) -> Result<Work<'a>, SessionError> {
        let id = match asked {
            Asked::Message(text) => return Ok(Work::Message(text)),
            Asked::Routine(id) => id,
        };
        let now = self.clock.now();
        let claimed = with_store(Arc::clone(session), move |store| {
            Ok(store.claim_routine(id, now)?)
        });
        let draft = claimed.await?.ok_or(SessionError::RoutineNotDue)?;
        Ok(Work::Routine(RoutineRequest {
            text: draft.text,
            cap: draft.cap,
        }))
    }

    /// Annule le tour en cours du profil actif ; rend vrai s'il y en avait un.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn cancel_turn(&self) -> Result<bool, SessionError> {
        match self.session.lock().await.clone() {
            Some(session) => session.cancel_turn(),
            None => Ok(false),
        }
    }

    /// Arrêt d'urgence (ADR-0009) : annule le tour en cours, ses confirmations et une
    /// compaction en cours. Il ferme aussi le micro et fait taire NEXUS. Sans rien en cours, il ne
    /// fait rien.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn emergency_stop(&self) -> Result<bool, SessionError> {
        // Un micro qui ne se ferme pas ne doit pas empêcher l'arrêt du tour.
        if let Err(error) = self.cancel_listening().await {
            tracing::error!(%error, "micro non fermé par l'arrêt d'urgence");
        }
        // Le micro reste fermé jusqu'à ce que l'utilisateur reprenne l'attente.
        if let Err(error) = self.pause_waking(true).await {
            tracing::error!(%error, "attente non coupée par l'arrêt d'urgence");
        }
        if let Err(error) = self.stop_speaking().await {
            tracing::error!(%error, "lecture non coupée par l'arrêt d'urgence");
        }
        let stopped = self.cancel_turn().await?;
        tracing::info!(stopped, "arrêt d'urgence");
        Ok(stopped)
    }

    /// Transmet la réponse de l'utilisateur à la demande de confirmation `id`.
    ///
    /// # Errors
    ///
    /// [`SessionError::ConfirmationUnknown`] si la demande est inconnue, expirée ou déjà
    /// tranchée.
    pub async fn answer_confirmation(&self, id: u32, approved: bool) -> Result<(), SessionError> {
        self.active().await?.broker.answer(id, approved)
    }

    /// Archive la conversation ouverte et en commence une nouvelle.
    ///
    /// # Errors
    ///
    /// Pas de profil actif, tour en cours, clé absente ou stockage en échec.
    pub async fn new_conversation(&self) -> Result<(), SessionError> {
        let session = self.active().await?;
        let mut agent = take_agent(&session)?;
        // La réponse encore lue disparaît de l'écran.
        session.speech.silence()?;
        // Un jeton est posé pour que le verrouillage voie cette opération comme un tour.
        let turn = session.begin_turn(Arc::new(|_event| {}))?;
        if let Some(agent) = self.ready_agent(&session, &mut agent, &turn.cancel).await? {
            agent.start_new_conversation().await?;
        }
        Ok(())
    }

    /// Agent de la session, créé au besoin ; rien si le tour a été annulé entre-temps.
    async fn ready_agent<'a>(
        &self,
        session: &Session,
        slot: &'a mut AgentSlot,
        cancel: &CancellationToken,
    ) -> Result<Option<&'a mut Agent>, SessionError> {
        if slot.is_none() {
            **slot = Some(self.build_agent(session).await?);
        }
        if cancel.is_cancelled() {
            return Ok(None);
        }
        Ok(slot.as_mut())
    }

    async fn build_agent(&self, session: &Session) -> Result<Agent, SessionError> {
        let vault = Arc::clone(&self.vault);
        let key = blocking(move || vault.read())
            .await?
            .ok_or(SessionError::ApiKeyMissing)?;
        let agent = (self.agent_factory)(
            &key,
            Arc::clone(&session.store),
            Arc::clone(&self.clock),
            Arc::clone(&session.broker) as _,
            session.settings.subscribe(),
        )?;
        Ok(agent)
    }
}

/// Verrou de l'agent de la session : un seul tour à la fois.
fn take_agent(session: &Session) -> Result<AgentSlot, SessionError> {
    Arc::clone(&session.agent)
        .try_lock_owned()
        .map_err(|_busy| SessionError::TurnInProgress)
}

/// Mène le tour et relaie ses événements jusqu'à sa fin.
async fn run_turn(
    agent: &mut Agent,
    work: &Work<'_>,
    relayed: Relayed<'_>,
    confirmations: UnboundedReceiver<TurnEventDto>,
    cancel: &CancellationToken,
) -> Result<TurnOutcome, SessionError> {
    let (events, agent_events) = unbounded_channel();
    let turn = async move {
        let outcome = match work {
            Work::Message(text) => agent.send(text, &events, cancel).await,
            Work::Routine(routine) => agent.run_routine(routine, &events, cancel).await,
        };
        // Fermer le canal termine le relais.
        drop(events);
        outcome
    };
    let (outcome, ()) = tokio::join!(turn, relay(agent_events, confirmations, relayed));
    Ok(outcome?)
}

/// Relaie les événements dans leur ordre : l'agent émet le sien avant d'attendre une
/// confirmation, et ses événements passent en priorité, donc jamais après la demande qui suit.
async fn relay(
    mut agent_events: UnboundedReceiver<TurnEvent>,
    mut confirmations: UnboundedReceiver<TurnEventDto>,
    relayed: Relayed<'_>,
) {
    let sink = relayed.sink;
    loop {
        tokio::select! {
            biased;
            event = agent_events.recv() => match event {
                Some(event) => match TurnEventDto::from_agent(event) {
                    Some(event) => sink(event),
                    // Un rappel a changé : l'ordonnanceur recopie l'index sans attendre la fin
                    // du tour.
                    None => relayed.alarms_changed.notify_one(),
                },
                None => break,
            },
            Some(event) = confirmations.recv() => sink(event),
        }
    }
    while let Ok(event) = confirmations.try_recv() {
        sink(event);
    }
}

/// Destinataires du relais : l'interface, et l'ordonnanceur pour les rappels.
#[derive(Clone, Copy)]
struct Relayed<'a> {
    sink: &'a EventSink,
    alarms_changed: &'a tokio::sync::Notify,
}
