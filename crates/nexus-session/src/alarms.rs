//! Index commun des rappels (ADR-0016, D4) : la session recopie dans le registre l'instant de
//! chaque rappel en attente du profil, jamais son texte. L'ordonnanceur lit cet index, même quand
//! le profil est verrouillé ; au déverrouillage, la session reprend d'abord ce qu'il y a noté.

use std::sync::Arc;

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::reminder_audit::settle_reminder;

impl AppCore {
    /// Recopie les rappels en attente de `session` dans le registre. Un échec est journalisé sans
    /// bloquer l'utilisateur : la prochaine recopie, au plus tard au prochain réveil de
    /// l'ordonnanceur, rattrape l'index.
    pub(crate) async fn sync_alarms(&self, session: &Session) {
        let _alarms = self.alarm_lock.lock().await;
        self.sync_alarms_locked(session).await;
    }

    /// Comme [`Self::sync_alarms`], verrou des rappels déjà pris.
    pub(crate) async fn sync_alarms_locked(&self, session: &Session) {
        if let Err(error) = self.try_sync_alarms(session).await {
            tracing::warn!(%error, "index des rappels non mis à jour");
        }
    }

    /// À l'ouverture du profil : reporte dans sa base les sonneries notées pendant qu'il était
    /// verrouillé, puis recopie l'index. Un rappel déjà sonné ne sonne donc pas une seconde fois.
    pub(crate) async fn adopt_alarms(&self, session: &Session) {
        let _alarms = self.alarm_lock.lock().await;
        if let Err(error) = self.settle_alarms(session).await {
            tracing::warn!(%error, "sonneries du profil non reprises");
        }
        self.sync_alarms_locked(session).await;
    }

    /// Ferme `session`, puis recopie ses rappels même si la fermeture a échoué : la session est
    /// déjà retirée, et l'index ne doit pas rester périmé.
    pub(crate) async fn close_and_sync(&self, session: &Session) -> Result<(), SessionError> {
        // Le micro se ferme avant tout le reste, que Windows peut ralentir ; `close` y revient et rend
        // un éventuel échec.
        if let Err(error) = session.listening.close() {
            tracing::error!(%error, "micro non fermé au verrouillage");
        }
        if let Err(error) = session.waking.close() {
            tracing::error!(%error, "attente non fermée au verrouillage");
        }
        // Effacées avant d'attendre la fin du tour : une fermeture coupée par un délai les efface.
        self.clear_notices(&session.profile).await;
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

    /// Reprend chaque sonnerie notée, puis la retire de l'index aussitôt : un arrêt entre deux
    /// sonneries n'en consigne aucune deux fois.
    async fn settle_alarms(&self, session: &Session) -> Result<(), SessionError> {
        let profile = session.profile.clone();
        let settled = self
            .with_registry(move |registry| Ok(registry.settled_alarms(&profile)?))
            .await?;
        for alarm in settled {
            let store = Arc::clone(&session.store);
            let (id, state) = (alarm.reminder, alarm.state);
            let at = alarm.settled_at.unwrap_or(alarm.due_at);
            blocking(move || settle_reminder(&mut *lock(&store)?, id, state, at)).await?;
            self.with_registry(move |registry| Ok(registry.remove_alarm(&alarm)?))
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use nexus_core::ProfileId;
    use nexus_storage::{AlarmState, ReminderDraft, ReminderId, ReminderState};

    use crate::test_support::{Harness, now, pin, unlocked_harness};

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

    async fn indexed(harness: &Harness) -> Vec<(ReminderId, AlarmState)> {
        harness
            .core
            .with_registry(|registry| Ok(registry.alarms_of(&melvyn())?))
            .await
            .expect("index lu")
            .into_iter()
            .map(|alarm| (alarm.reminder, alarm.state))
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
        assert_eq!(indexed(&harness).await, [(id, AlarmState::Pending)]);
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
            .unlock_profile("melvyn", pin())
            .await
            .expect("profil déverrouillé");

        // Assert
        assert_eq!(indexed(&harness).await, [(id, AlarmState::Pending)]);
    }

    #[tokio::test]
    async fn should_mark_reminder_notified_when_it_rang_while_locked() {
        // Arrange
        let harness = unlocked_harness().await;
        let id = scheduled(&harness).await;
        harness
            .core
            .lock_profile()
            .await
            .expect("profil verrouillé");
        harness
            .core
            .with_registry(move |registry| {
                let alarm = registry.alarms_of(&melvyn())?.remove(0);
                registry.move_alarm(&alarm, AlarmState::Pending, AlarmState::Notified, now())?;
                Ok(())
            })
            .await
            .expect("sonnerie notée");

        // Act
        harness
            .core
            .unlock_profile("melvyn", pin())
            .await
            .expect("profil déverrouillé");

        // Assert
        let session = harness.core.active().await.expect("session ouverte");
        let state = session
            .store
            .lock()
            .expect("verrou libre")
            .reminder(id)
            .expect("lu")
            .state;
        assert_eq!(
            (state, indexed(&harness).await),
            (ReminderState::Notified, vec![])
        );
    }
}
