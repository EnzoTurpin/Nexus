//! Trace d'une sonnerie dans la base du profil (ADR-0016, D6) : l'état du rappel et une entrée
//! d'audit, sans texte.

use jiff::Timestamp;
use nexus_core::{Capability, Decision, RiskLevel};
use nexus_storage::{
    ActionOutcome, AlarmState, AuditEntry, ProfileStore, ReminderId, ReminderState, StorageError,
};

use crate::error::SessionError;

/// Nom consigné dans l'audit pour une notification de rappel ; ce n'est pas un outil du modèle.
pub(crate) const NOTIFICATION_ACTION: &str = "reminder_notification";

/// État du rappel dans la base du profil pour une sonnerie notée `alarm`. Une sonnerie restée
/// « en cours » (application arrêtée pendant l'appel à Windows) compte comme manquée : le rappel
/// sera signalé plutôt que perdu.
pub(crate) const fn settled_reminder_state(alarm: AlarmState) -> ReminderState {
    match alarm {
        AlarmState::Notified => ReminderState::Notified,
        AlarmState::Pending | AlarmState::Firing | AlarmState::Missed | AlarmState::Failed => {
            ReminderState::Missed
        }
    }
}

/// Note dans la base du profil l'issue `alarm` du rappel `id` : son état, puis l'audit. Un
/// rappel annulé ou disparu entre-temps garde son état, mais la sonnerie est consignée. Le rappel
/// du profil ouvert est marqué sonné avant l'appel à Windows : si l'appel a été interrompu ou
/// refusé, il redevient manqué.
pub(crate) fn settle_reminder(
    store: &mut ProfileStore,
    id: ReminderId,
    alarm: AlarmState,
    at: Timestamp,
) -> Result<(), SessionError> {
    let settled = match store.set_reminder_state(id, settled_reminder_state(alarm), at) {
        Err(StorageError::ReminderChanged)
            if matches!(alarm, AlarmState::Firing | AlarmState::Failed) =>
        {
            store.mark_reminder_unnotified(id, at)
        }
        other => other,
    };
    match settled {
        Ok(()) => {}
        Err(StorageError::ReminderChanged | StorageError::ReminderNotFound) => {
            tracing::debug!("sonnerie d'un rappel qui n'était plus en attente");
        }
        Err(error) => return Err(error.into()),
    }
    record_notification(store, id, alarm, at)?;
    Ok(())
}

/// Consigne la sonnerie du rappel `id` dans l'audit du profil, avec son identifiant technique.
pub(crate) fn record_notification(
    store: &mut ProfileStore,
    id: ReminderId,
    alarm: AlarmState,
    at: Timestamp,
) -> Result<(), StorageError> {
    let outcome = match alarm {
        AlarmState::Notified => ActionOutcome::Succeeded,
        AlarmState::Missed => ActionOutcome::NotRun,
        AlarmState::Pending | AlarmState::Firing | AlarmState::Failed => ActionOutcome::Failed,
    };
    let entry = AuditEntry {
        tool: NOTIFICATION_ACTION,
        capability: Capability::Organization,
        risk: RiskLevel::Read,
        decision: Decision::Allow,
        user_response: None,
        outcome,
        call_id: Some(format!("reminder:{}", id.as_i64())),
    };
    store.record_action(&entry, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_count_reminder_missed_when_notification_left_firing() {
        // Act
        let state = settled_reminder_state(AlarmState::Firing);

        // Assert
        assert_eq!(state, ReminderState::Missed);
    }

    #[test]
    fn should_count_reminder_notified_when_notification_shown() {
        // Act
        let state = settled_reminder_state(AlarmState::Notified);

        // Assert
        assert_eq!(state, ReminderState::Notified);
    }
}
