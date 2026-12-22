//! Courtier de confirmation (ADR-0014) : relaie les demandes de l'agent à l'interface et rend
//! la réponse de l'utilisateur.
//!
//! Chaque demande porte un identifiant à usage unique et expire en refus : une boîte de dialogue
//! ancienne ne peut pas approuver une demande plus récente.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use nexus_agent::confirmation::{
    ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer,
};
use tokio::sync::oneshot;

use crate::error::SessionError;
use crate::ipc::{ClosedReason, TurnEventDto, capability_name, display_text, fits_confirmation};

/// Délai après lequel une demande sans réponse vaut refus.
pub const CONFIRMATION_TTL: Duration = Duration::from_secs(120);

/// Destinataire des événements du tour en cours.
pub type EventSink = Arc<dyn Fn(TurnEventDto) + Send + Sync>;

#[derive(Default)]
struct State {
    pending: HashMap<u32, oneshot::Sender<ConfirmationAnswer>>,
    sink: Option<EventSink>,
}

/// Courtier d'une session : un seul tour, donc un seul destinataire, à la fois.
pub(crate) struct ConfirmationBroker {
    state: Mutex<State>,
    ttl: Duration,
    ids: Arc<AtomicU32>,
}

impl ConfirmationBroker {
    /// `ids` est partagé par les courtiers de toutes les sessions.
    pub(crate) fn new(ttl: Duration, ids: Arc<AtomicU32>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            ttl,
            ids,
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
        // L'attente a pu se terminer au même instant (expiration, arrêt) : la demande est close.
        if sender.is_closed() {
            return Err(SessionError::ConfirmationUnknown);
        }
        // Annoncée avant la réponse : la fermeture précède toujours ce que l'agent fait ensuite.
        if let Some(sink) = sink {
            sink(TurnEventDto::ConfirmationClosed {
                id,
                reason: ClosedReason::Answered,
            });
        }
        let answer = if approved {
            ConfirmationAnswer::Approved
        } else {
            ConfirmationAnswer::Rejected
        };
        if sender.send(answer).is_err() {
            return Err(SessionError::ConfirmationUnknown);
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
        // Après 2^32 demandes le compteur repart à zéro : une demande aussi ancienne a expiré
        // depuis longtemps.
        let id = self.ids.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let (sender, receiver) = oneshot::channel();
        state.pending.insert(id, sender);
        drop(state);
        sink(TurnEventDto::ConfirmationRequested {
            id,
            tool: request.tool,
            capability: capability_name(request.capability),
            risk: request.risk.as_str(),
            action: request.text.action,
            detail: display_text(&request.text.detail),
            place: request.text.place.as_deref().map(display_text),
            replaced: request.text.replaced.as_deref().map(display_text),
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

    #[cfg(test)]
    pub(crate) fn ids(&self) -> Arc<AtomicU32> {
        Arc::clone(&self.ids)
    }

    fn lock(&self) -> Result<MutexGuard<'_, State>, SessionError> {
        crate::core::lock(&self.state)
    }
}

/// Le texte de la demande tient dans la boîte : sinon l'utilisateur approuverait sans tout voir.
fn fits(request: &ConfirmationRequest) -> bool {
    fits_confirmation(&request.text.detail)
        && [&request.text.place, &request.text.replaced]
            .into_iter()
            .flatten()
            .all(|text| fits_confirmation(text))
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
        if !fits(request) {
            tracing::warn!(
                tool = request.tool,
                "texte de confirmation trop long : refusée"
            );
            return Box::pin(async { ConfirmationAnswer::Rejected });
        }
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use nexus_agent::confirmation::ConfirmationText;
    use nexus_core::{Capability, RiskLevel};

    use super::*;
    use crate::ipc::MAX_CONFIRMATION_TEXT_CHARS;

    fn request(detail: String, replaced: Option<String>) -> ConfirmationRequest {
        ConfirmationRequest {
            tool: "update_memory",
            capability: Capability::Memory,
            risk: RiskLevel::Sensitive,
            text: ConfirmationText {
                action: "tools.memory.update",
                detail,
                place: None,
                replaced,
            },
        }
    }

    /// Courtier branché sur une interface qui compte les demandes reçues sans y répondre.
    fn counting_broker() -> (ConfirmationBroker, Arc<AtomicUsize>) {
        let broker = ConfirmationBroker::new(Duration::from_millis(10), Arc::default());
        let shown = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&shown);
        broker
            .attach(Arc::new(move |event| {
                if matches!(event, TurnEventDto::ConfirmationRequested { .. }) {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            }))
            .expect("interface branchée");
        (broker, shown)
    }

    #[tokio::test]
    async fn should_reject_without_asking_when_detail_is_too_long() {
        // Arrange
        let (broker, shown) = counting_broker();
        let long = request("a".repeat(MAX_CONFIRMATION_TEXT_CHARS + 1), None);

        // Act
        let answer = broker.confirm(&long).await;

        // Assert
        assert_eq!(answer, ConfirmationAnswer::Rejected);
        assert_eq!(shown.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn should_reject_without_asking_when_replaced_text_is_too_long() {
        // Arrange
        let (broker, shown) = counting_broker();
        let long = request(
            "court".to_owned(),
            Some("a".repeat(MAX_CONFIRMATION_TEXT_CHARS + 1)),
        );

        // Act
        let answer = broker.confirm(&long).await;

        // Assert
        assert_eq!(answer, ConfirmationAnswer::Rejected);
        assert_eq!(shown.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn should_ask_the_interface_when_text_fits() {
        // Arrange
        let (broker, shown) = counting_broker();
        let short = request("a".repeat(MAX_CONFIRMATION_TEXT_CHARS), None);

        // Act
        broker.confirm(&short).await;

        // Assert
        assert_eq!(shown.load(Ordering::Relaxed), 1);
    }
}
