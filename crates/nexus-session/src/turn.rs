//! Tours de conversation : envoi, annulation, arrêt d'urgence et réponses aux confirmations.

use std::sync::Arc;

use nexus_agent::{Agent, CancellationToken, TurnEvent};
use tokio::sync::OwnedMutexGuard;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::broker::EventSink;
use crate::core::{AppCore, Session, lock};
use crate::error::SessionError;
use crate::ipc::{TurnEventDto, TurnOutcomeDto};

/// Longueur maximale d'un message, vérifiée avant tout appel à l'API.
pub const MAX_MESSAGE_CHARS: usize = 100_000;

impl AppCore {
    /// Envoie `text` à l'agent du profil actif et relaie les événements du tour à `sink`.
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
        if text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(SessionError::MessageTooLong);
        }
        let session = self.active().await?;
        let Ok(mut agent) = Arc::clone(&session.agent).try_lock_owned() else {
            return Err(SessionError::TurnInProgress);
        };
        // Le profil a pu être verrouillé pendant que ce tour attendait l'agent.
        if session.is_closed() {
            return Err(SessionError::NoActiveProfile);
        }
        if agent.is_none() {
            *agent = Some(self.build_agent(&session).await?);
        }
        let cancel = CancellationToken::new();
        *lock(&session.turn)? = Some(cancel.clone());
        session.broker.attach(Arc::clone(&sink))?;
        let outcome = run_turn(&mut agent, text, &sink, &cancel).await;
        session.broker.detach()?;
        *lock(&session.turn)? = None;
        Ok(outcome?.into())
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
    /// compaction en cours. Sans tour, il ne fait rien.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn emergency_stop(&self) -> Result<bool, SessionError> {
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
        let Ok(mut agent) = Arc::clone(&session.agent).try_lock_owned() else {
            return Err(SessionError::TurnInProgress);
        };
        if agent.is_none() {
            *agent = Some(self.build_agent(&session).await?);
        }
        let Some(agent) = agent.as_mut() else {
            return Err(SessionError::Internal);
        };
        agent.start_new_conversation().await?;
        Ok(())
    }

    async fn build_agent(&self, session: &Session) -> Result<Agent, SessionError> {
        let vault = Arc::clone(&self.vault);
        let key = crate::core::blocking(move || vault.read())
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

/// Mène le tour et relaie ses événements jusqu'à sa fin.
async fn run_turn(
    agent: &mut OwnedMutexGuard<Option<Agent>>,
    text: &str,
    sink: &EventSink,
    cancel: &CancellationToken,
) -> Result<nexus_agent::TurnOutcome, SessionError> {
    let Some(agent) = agent.as_mut() else {
        return Err(SessionError::Internal);
    };
    let (events, receiver) = unbounded_channel();
    let turn = async move {
        let outcome = agent.send(text, &events, cancel).await;
        // Fermer le canal termine le relais.
        drop(events);
        outcome
    };
    let (outcome, ()) = tokio::join!(turn, relay(receiver, sink));
    Ok(outcome?)
}

async fn relay(mut receiver: UnboundedReceiver<TurnEvent>, sink: &EventSink) {
    while let Some(event) = receiver.recv().await {
        sink(TurnEventDto::from(event));
    }
}
