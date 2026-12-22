//! Rappels du profil (ADR-0016) : un texte court et un instant. Le texte ne quitte jamais cette
//! base ; le registre commun n'en reçoit que l'instant, par [`ProfileStore::pending_alarms`].
//!
//! Annuler se fait seulement si le rappel vaut encore ce qui a été montré à l'utilisateur et
//! n'a pas encore sonné.

use std::fmt;

use jiff::Timestamp;
use rusqlite::{OptionalExtension, Row, params};

use super::ProfileStore;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;

/// Nombre maximal de rappels à venir par profil : l'index commun reste petit.
pub const MAX_PENDING_REMINDERS: u32 = 100;

/// Identifiant d'un rappel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReminderId(i64);

impl ReminderId {
    /// Identifiant tel que l'agent le transmet au modèle, ou que le registre le recopie.
    #[must_use]
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// Valeur brute de l'identifiant.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// Ce qu'on écrit d'un rappel : son texte et son instant.
#[derive(Clone, PartialEq, Eq)]
pub struct ReminderDraft {
    pub text: String,
    pub due_at: Timestamp,
}

impl fmt::Debug for ReminderDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReminderDraft")
            .field("due_at", &self.due_at)
            .finish_non_exhaustive()
    }
}

/// État d'un rappel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderState {
    /// Pas encore sonné.
    Pending,
    /// La notification est partie.
    Notified,
    /// L'échéance est passée sans notification à temps.
    Missed,
    /// Annulé avant de sonner.
    Cancelled,
}

impl ReminderState {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Notified => "notified",
            Self::Missed => "missed",
            Self::Cancelled => "cancelled",
        }
    }

    fn parse(text: &str) -> Result<Self, StorageError> {
        match text {
            "pending" => Ok(Self::Pending),
            "notified" => Ok(Self::Notified),
            "missed" => Ok(Self::Missed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(StorageError::CorruptValue),
        }
    }
}

/// Rappel relu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    pub id: ReminderId,
    pub draft: ReminderDraft,
    pub state: ReminderState,
}

pub(super) const REMINDER_COLUMNS: &str = "id, text, due_at_ms, state";

pub(super) fn reminder_from_row(row: &Row<'_>) -> Result<Reminder, StorageError> {
    let state: String = row.get(3)?;
    Ok(Reminder {
        id: ReminderId(row.get(0)?),
        draft: ReminderDraft {
            text: row.get(1)?,
            due_at: from_millis(row.get(2)?)?,
        },
        state: ReminderState::parse(&state)?,
    })
}

impl ProfileStore {
    /// Rappel d'identifiant `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ReminderNotFound`] si aucun rappel ne porte cet identifiant.
    pub fn reminder(&self, id: ReminderId) -> Result<Reminder, StorageError> {
        let sql = format!("SELECT {REMINDER_COLUMNS} FROM reminders WHERE id = ?1");
        self.connection
            .query_row(&sql, [id.0], |row| Ok(reminder_from_row(row)))
            .optional()?
            .ok_or(StorageError::ReminderNotFound)?
    }

    /// Programme un rappel. L'appelant vérifie que l'instant est à venir.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyReminder`] si le texte est vide,
    /// [`StorageError::TooManyReminders`] si le profil a déjà [`MAX_PENDING_REMINDERS`] rappels
    /// en attente.
    pub fn add_reminder(
        &mut self,
        draft: &ReminderDraft,
        now: Timestamp,
    ) -> Result<ReminderId, StorageError> {
        if draft.text.trim().is_empty() {
            return Err(StorageError::EmptyReminder);
        }
        if self.upcoming_count(now)? >= MAX_PENDING_REMINDERS {
            return Err(StorageError::TooManyReminders);
        }
        self.connection.execute(
            "INSERT INTO reminders (text, due_at_ms, created_at_ms, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?3)",
            params![draft.text, to_millis(draft.due_at), to_millis(now)],
        )?;
        Ok(ReminderId(self.connection.last_insert_rowid()))
    }

    /// Annule le rappel `id`, s'il vaut encore `expected` et n'a pas sonné.
    ///
    /// # Errors
    ///
    /// [`StorageError::ReminderChanged`] si le rappel a changé ou n'est plus en attente,
    /// [`StorageError::ReminderNotFound`] s'il n'existe pas.
    pub fn cancel_reminder_if_unchanged(
        &mut self,
        id: ReminderId,
        expected: &ReminderDraft,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE reminders SET state = 'cancelled', updated_at_ms = ?4 \
             WHERE id = ?1 AND text = ?2 AND due_at_ms = ?3 AND state = 'pending'",
            params![
                id.0,
                expected.text,
                to_millis(expected.due_at),
                to_millis(now)
            ],
        )?;
        self.ensure_changed(id, changed)
    }

    /// Fait passer le rappel `id`, encore en attente, à l'état `state` : un rappel sonné, manqué
    /// ou annulé ne revient jamais en arrière.
    ///
    /// # Errors
    ///
    /// [`StorageError::ReminderChanged`] si le rappel n'est plus en attente,
    /// [`StorageError::ReminderNotFound`] s'il n'existe pas.
    pub fn set_reminder_state(
        &mut self,
        id: ReminderId,
        state: ReminderState,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE reminders SET state = ?2, updated_at_ms = ?3 WHERE id = ?1 AND state = 'pending'",
            params![id.0, state.as_str(), to_millis(now)],
        )?;
        self.ensure_changed(id, changed)
    }

    /// Note manqué le rappel `id`, marqué sonné juste avant que Windows refuse sa notification.
    ///
    /// # Errors
    ///
    /// [`StorageError::ReminderChanged`] si le rappel n'est pas marqué sonné,
    /// [`StorageError::ReminderNotFound`] s'il n'existe pas.
    pub fn mark_reminder_unnotified(
        &mut self,
        id: ReminderId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE reminders SET state = 'missed', updated_at_ms = ?2 WHERE id = ?1 AND state = 'notified'",
            params![id.0, to_millis(now)],
        )?;
        self.ensure_changed(id, changed)
    }

    /// Sans ligne modifiée, distingue le rappel absent du rappel qui n'était plus celui attendu.
    fn ensure_changed(&self, id: ReminderId, changed: usize) -> Result<(), StorageError> {
        if changed > 0 {
            return Ok(());
        }
        self.reminder(id)?;
        Err(StorageError::ReminderChanged)
    }

    /// Au plus `limit` rappels en attente, le plus proche d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn pending_reminders(&self, limit: u32) -> Result<Vec<Reminder>, StorageError> {
        let sql = format!(
            "SELECT {REMINDER_COLUMNS} FROM reminders WHERE state = 'pending' \
             ORDER BY due_at_ms, id LIMIT ?1"
        );
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map([i64::from(limit)], |row| Ok(reminder_from_row(row)))?;
        rows.map(|row| row?).collect()
    }

    /// Identifiant et instant de chaque rappel en attente, sans texte : ce que le registre commun
    /// peut recopier (ADR-0016, D4).
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn pending_alarms(&self) -> Result<Vec<(ReminderId, Timestamp)>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, due_at_ms FROM reminders WHERE state = 'pending' ORDER BY due_at_ms, id",
        )?;
        let rows =
            statement.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
        rows.map(|row| {
            let (id, due_ms) = row?;
            Ok((ReminderId(id), from_millis(due_ms)?))
        })
        .collect()
    }

    // Un rappel échu mais pas encore marqué ne bloque pas les nouveaux.
    fn upcoming_count(&self, now: Timestamp) -> Result<u32, StorageError> {
        let count: u32 = self.connection.query_row(
            "SELECT count(*) FROM reminders WHERE state = 'pending' AND due_at_ms > ?1",
            [to_millis(now)],
            |row| row.get(0),
        )?;
        Ok(count)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use jiff::SignedDuration;

    use super::*;
    use crate::profile_store::tests::now;

    pub(crate) fn draft(text: &str) -> ReminderDraft {
        ReminderDraft {
            text: text.to_owned(),
            due_at: now() + SignedDuration::from_hours(2),
        }
    }

    fn store_with_reminder(text: &str) -> (ProfileStore, ReminderId) {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store
            .add_reminder(&draft(text), now())
            .expect("rappel ajouté");
        (store, id)
    }

    #[test]
    fn should_keep_reminder_pending_when_added() {
        // Arrange
        let (store, id) = store_with_reminder("appeler Maman");

        // Act
        let reminder = store.reminder(id).expect("rappel lu");

        // Assert
        assert_eq!(
            (reminder.draft, reminder.state),
            (draft("appeler Maman"), ReminderState::Pending)
        );
    }

    #[test]
    fn should_reject_reminder_when_text_blank() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.add_reminder(&draft(" "), now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyReminder)));
    }

    #[test]
    fn should_refuse_reminder_when_too_many_pending() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        for _ in 0..MAX_PENDING_REMINDERS {
            store
                .add_reminder(&draft("x"), now())
                .expect("rappel ajouté");
        }

        // Act
        let result = store.add_reminder(&draft("un de trop"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::TooManyReminders)));
    }

    #[test]
    fn should_accept_reminder_when_hundred_pending_are_already_due() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        for _ in 0..MAX_PENDING_REMINDERS {
            store
                .add_reminder(&draft("x"), now())
                .expect("rappel ajouté");
        }
        let later = now() + SignedDuration::from_hours(3);

        // Act
        let result = store.add_reminder(&draft("après"), later);

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn should_mark_reminder_missed_when_notification_refused_after_claim() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");
        store
            .set_reminder_state(id, ReminderState::Notified, now())
            .expect("marqué sonné");

        // Act
        store.mark_reminder_unnotified(id, now()).expect("corrigé");

        // Assert
        assert_eq!(store.reminder(id).expect("lu").state, ReminderState::Missed);
    }

    #[test]
    fn should_refuse_unnotify_when_reminder_still_pending() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");

        // Act
        let changed = store.mark_reminder_unnotified(id, now());

        // Assert
        assert!(matches!(changed, Err(StorageError::ReminderChanged)));
    }

    #[test]
    fn should_cancel_reminder_when_unchanged_since_shown() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");

        // Act
        store
            .cancel_reminder_if_unchanged(id, &draft("thé"), now())
            .expect("rappel annulé");

        // Assert
        assert_eq!(
            store.reminder(id).expect("lu").state,
            ReminderState::Cancelled
        );
    }

    #[test]
    fn should_refuse_cancel_when_reminder_already_rang() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");
        store
            .set_reminder_state(id, ReminderState::Notified, now())
            .expect("sonné");

        // Act
        let result = store.cancel_reminder_if_unchanged(id, &draft("thé"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ReminderChanged)));
    }

    #[test]
    fn should_refuse_cancel_when_text_changed_since_shown() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");

        // Act
        let result = store.cancel_reminder_if_unchanged(id, &draft("café"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ReminderChanged)));
    }

    #[test]
    fn should_never_reopen_reminder_when_already_notified() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");
        store
            .set_reminder_state(id, ReminderState::Notified, now())
            .expect("sonné");

        // Act
        let result = store.set_reminder_state(id, ReminderState::Pending, now());

        // Assert
        assert!(matches!(result, Err(StorageError::ReminderChanged)));
    }

    #[test]
    fn should_report_not_found_when_cancelling_missing_reminder() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.cancel_reminder_if_unchanged(ReminderId(7), &draft("thé"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ReminderNotFound)));
    }

    #[test]
    fn should_list_only_pending_reminders_when_one_cancelled() {
        // Arrange
        let (mut store, id) = store_with_reminder("thé");
        store.add_reminder(&draft("café"), now()).expect("ajouté");
        store
            .set_reminder_state(id, ReminderState::Cancelled, now())
            .expect("annulé");

        // Act
        let pending = store.pending_reminders(10).expect("rappels lus");

        // Assert
        assert_eq!(pending.len(), 1);
    }

    #[test]
    fn should_give_pending_instants_without_text_when_alarms_read() {
        // Arrange
        let (store, id) = store_with_reminder("thé");

        // Act
        let alarms = store.pending_alarms().expect("alarmes lues");

        // Assert
        assert_eq!(alarms, [(id, draft("thé").due_at)]);
    }

    #[test]
    fn should_hide_text_when_reminder_formatted_for_debug() {
        // Arrange
        let (store, id) = store_with_reminder("cadeau secret");

        // Act
        let shown = format!("{:?}", store.reminder(id).expect("lu"));

        // Assert
        assert!(!shown.contains("secret"));
    }
}
