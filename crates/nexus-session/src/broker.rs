//! Courtier de confirmation (ADR-0014) : relaie les demandes de l'agent à l'interface et rend
//! la réponse de l'utilisateur.
//!
//! Chaque demande porte un identifiant à usage unique et expire en refus : une boîte de dialogue
//! ancienne ne peut pas approuver une demande plus récente.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use nexus_agent::confirmation::{
    ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer,
};
use tokio::sync::oneshot;

use crate::error::SessionError;
use crate::ipc::{ClosedReason, TurnEventDto, capability_name};

/// Délai après lequel une demande sans réponse vaut refus.
pub const CONFIRMATION_TTL: Duration = Duration::from_secs(120);

/// Destinataire des événements du tour en cours.
pub type EventSink = Arc<dyn Fn(TurnEventDto) + Send + Sync>;

#[derive(Default)]
struct State {
    next_id: u32,
    pending: HashMap<u32, oneshot::Sender<ConfirmationAnswer>>,
    sink: Option<EventSink>,
}

/// Courtier d'une session : un seul tour, donc un seul destinataire, à la fois.
pub(crate) struct ConfirmationBroker {
    state: Mutex<State>,
    ttl: Duration,
}

impl ConfirmationBroker {
    pub(crate) fn new(ttl: Duration) -> Self {
        Self {
            state: Mutex::new(State::default()),
            ttl,
        }
    }

    /// Branche le destinataire des demandes du tour qui commence.
    pub(crate) fn attach(&self, sink: EventSink) -> Result<(), SessionError> {
        self.lock()?.sink = Some(sink);
        Ok(())
    }

    /// Débranche le destinataire à la fin du tour : une demande restée ouverte est refusée.
    pub(crate) fn detach(&self) -> Result<(), SessionError> {
        let mut state = self.lock()?;
        state.sink = None;
        state.pending.clear();
        Ok(())
    }

    /// Transmet la réponse de l'utilisateur à la demande `id`, une seule fois.
    pub(crate) fn answer(&self, id: u32, approved: bool) -> Result<(), SessionError> {
        let (sender, sink) = {
            let mut state = self.lock()?;
            let sender = state.pending.remove(&id);
            (sender, state.sink.clone())
        };
        let sender = sender.ok_or(SessionError::ConfirmationUnknown)?;
        let answer = if approved {
            ConfirmationAnswer::Approved
        } else {
            ConfirmationAnswer::Rejected
        };
        // L'attente a pu se terminer au même instant (expiration, arrêt) : la demande est close.
        if sender.send(answer).is_err() {
            return Err(SessionError::ConfirmationUnknown);
        }
        if let Some(sink) = sink {
            sink(TurnEventDto::ConfirmationClosed {
                id,
                reason: ClosedReason::Answered,
            });
        }
        Ok(())
    }

    /// Enregistre une demande et rend son identifiant, ou rien si aucun tour n'écoute.
    fn register(
        &self,
        request: &ConfirmationRequest,
    ) -> Option<(u32, EventSink, oneshot::Receiver<ConfirmationAnswer>)> {
        let mut state = match self.lock() {
            Ok(state) => state,
            Err(error) => {
                tracing::warn!(%error, "courtier de confirmation indisponible");
                return None;
            }
        };
        let sink = state.sink.clone()?;
        state.next_id = state.next_id.wrapping_add(1);
        let id = state.next_id;
        let (sender, receiver) = oneshot::channel();
        state.pending.insert(id, sender);
        drop(state);
        sink(TurnEventDto::ConfirmationRequested {
            id,
            tool: request.tool,
            capability: capability_name(request.capability),
            risk: request.risk.as_str(),
            action: request.text.action,
            detail: request.text.detail.clone(),
            replaced: request.text.replaced.clone(),
            expires_in_seconds: self.ttl.as_secs(),
        });
        Some((id, sink, receiver))
    }

    /// Retire la demande `id` si elle attend encore, et dit pourquoi elle se ferme.
    fn close(&self, id: u32, sink: &EventSink, reason: ClosedReason) {
        let still_pending = match self.lock() {
            Ok(mut state) => state.pending.remove(&id).is_some(),
            Err(error) => {
                tracing::warn!(%error, "courtier de confirmation indisponible");
                false
            }
        };
        if still_pending {
            sink(TurnEventDto::ConfirmationClosed { id, reason });
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, State>, SessionError> {
        self.state.lock().map_err(|_| SessionError::Internal)
    }
}

/// Ferme la demande si l'attente est abandonnée : arrêt d'urgence ou fin du tour.
struct Pending<'a> {
    broker: &'a ConfirmationBroker,
    id: u32,
    sink: EventSink,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        self.broker
            .close(self.id, &self.sink, ClosedReason::Cancelled);
    }
}

impl Confirmer for ConfirmationBroker {
    fn confirm<'a>(&'a self, request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        let Some((id, sink, receiver)) = self.register(request) else {
            tracing::warn!("demande de confirmation sans interface : refusée");
            return Box::pin(async { ConfirmationAnswer::Rejected });
        };
        let pending = Pending {
            broker: self,
            id,
            sink,
        };
        Box::pin(async move {
            match tokio::time::timeout(self.ttl, receiver).await {
                Ok(Ok(answer)) => answer,
                Ok(Err(_closed)) => ConfirmationAnswer::Rejected,
                Err(_elapsed) => {
                    tracing::info!("demande de confirmation expirée : refusée");
                    self.close(pending.id, &pending.sink, ClosedReason::Expired);
                    ConfirmationAnswer::Rejected
                }
            }
        })
    }
}
