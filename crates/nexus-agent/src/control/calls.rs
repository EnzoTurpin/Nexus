//! Appels à la fenêtre et au bureau, qui bloquent : hors du fil asynchrone.

use std::sync::Arc;

use super::pilot::{PilotError, PilotedWindow, WindowPilot};
use super::task::{INTERNAL, Stop, Task};

impl Task<'_> {
    pub(super) async fn take_over(&self) -> Result<(), Stop> {
        let cancel = self.context.side.cancel.clone();
        let taken = self
            .in_window(move |window| window.take_over(&cancel))
            .await?;
        if self.context.side.cancel.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        // Rien à essayer autrement : sans la main, la tâche s'arrête.
        taken.map_err(PilotError::ending)
    }

    /// Appelle la fenêtre ; un échec devient une raison pour Claude, ou la fin de la tâche.
    pub(super) async fn on_window<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn PilotedWindow) -> Result<T, PilotError> + Send + 'static,
    ) -> Result<Result<T, &'static str>, Stop> {
        match self.in_window(call).await? {
            Ok(value) => Ok(Ok(value)),
            Err(error) => match error.told()? {
                Err(message) => Ok(Err(message)),
                Ok(()) => Err(Stop::Ended(INTERNAL)),
            },
        }
    }

    /// Appelle la fenêtre hors du fil asynchrone.
    pub(super) async fn in_window<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn PilotedWindow) -> Result<T, PilotError> + Send + 'static,
    ) -> Result<Result<T, PilotError>, Stop> {
        in_window(&self.window, call).await
    }

    pub(super) async fn on_pilot(
        &self,
        call: impl FnOnce(&dyn WindowPilot) + Send + 'static,
    ) -> Result<(), Stop> {
        let pilot = Arc::clone(&self.pilot);
        let called = tokio::task::spawn_blocking(move || call(pilot.as_ref())).await;
        called.map_err(|error| lost(&error))
    }
}

/// Appelle `window` hors du fil asynchrone.
pub(super) async fn in_window<T: Send + 'static>(
    window: &Arc<dyn PilotedWindow>,
    call: impl FnOnce(&dyn PilotedWindow) -> Result<T, PilotError> + Send + 'static,
) -> Result<Result<T, PilotError>, Stop> {
    let window = Arc::clone(window);
    let called = tokio::task::spawn_blocking(move || call(window.as_ref())).await;
    called.map_err(|error| lost(&error))
}

/// Appel à Windows interrompu par une panique.
pub(super) fn lost(error: &tokio::task::JoinError) -> Stop {
    tracing::error!(%error, "appel à la fenêtre de la tâche interrompu");
    Stop::Ended(INTERNAL)
}
