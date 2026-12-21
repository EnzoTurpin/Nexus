//! Index commun des rappels (ADR-0016, D4) : la session recopie dans le registre l'instant de
//! chaque rappel en attente du profil, jamais son texte. L'ordonnanceur lit cet index, même quand
//! le profil est verrouillé.

use std::sync::Arc;

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;

impl AppCore {
    /// Recopie les rappels en attente de `session` dans le registre. Un échec est journalisé sans
    /// bloquer l'utilisateur : la prochaine recopie, au plus tard à la prochaine ouverture du
    /// profil, rattrape l'index.
    pub(crate) async fn sync_alarms(&self, session: &Session) {
        if let Err(error) = self.try_sync_alarms(session).await {
            tracing::warn!(%error, "index des rappels non mis à jour");
        }
    }

    /// Ferme `session`, puis recopie ses rappels même si la fermeture a échoué : la session est
    /// déjà retirée, et l'index ne doit pas rester périmé.
    pub(crate) async fn close_and_sync(&self, session: &Session) -> Result<(), SessionError> {
        let closed = session.close().await;
        self.sync_alarms(session).await;
        closed
    }

    async fn try_sync_alarms(&self, session: &Session) -> Result<(), SessionError> {
        let store = Arc::clone(&session.store);
        let alarms = blocking(move || Ok(lock(&store)?.pending_alarms()?)).await?;
        let profile = session.profile.clone();
        self.with_registry(move |registry| Ok(registry.replace_alarms(&profile, &alarms)?))
            .await
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use nexus_core::ProfileId;
    use nexus_storage::{ReminderDraft, ReminderId};

    use crate::test_support::{Harness, now, unlocked_harness};

    fn melvyn() -> ProfileId {
        "melvyn".parse().expect("identifiant valide")
    }

    async fn scheduled(harness: &Harness) -> ReminderId {
        let session = harness.core.active().await.expect("session ouverte");
        let draft = ReminderDraft {
            text: "appeler Maman".to_owned(),
            due_at: now() + SignedDuration::from_hours(1),
        };
        session
            .store
            .lock()
            .expect("verrou libre")
            .add_reminder(&draft, now())
            .expect("rappel programmé")
    }

    async fn indexed(harness: &Harness) -> Vec<ReminderId> {
        harness
            .core
            .with_registry(|registry| Ok(registry.alarms_of(&melvyn())?))
            .await
            .expect("index lu")
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    #[tokio::test]
    async fn should_index_pending_reminder_when_profile_locked() {
        // Arrange
        let harness = unlocked_harness().await;
        let id = scheduled(&harness).await;

        // Act
        harness
            .core
            .lock_profile()
            .await
            .expect("profil verrouillé");

        // Assert
        assert_eq!(indexed(&harness).await, [id]);
    }

    #[tokio::test]
    async fn should_index_pending_reminder_when_profile_unlocked_again() {
        // Arrange
        let harness = unlocked_harness().await;
        let id = scheduled(&harness).await;
        harness
            .core
            .with_registry(|registry| Ok(registry.replace_alarms(&melvyn(), &[])?))
            .await
            .expect("index vidé");

        // Act
        harness
            .core
            .unlock_profile("melvyn", crate::test_support::pin())
            .await
            .expect("profil déverrouillé");

        // Assert
        assert_eq!(indexed(&harness).await, [id]);
    }
}
