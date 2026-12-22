//! Rappels manqués que l'utilisateur n'a pas encore vus (ADR-0016, D7).

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use super::reminders::{REMINDER_COLUMNS, Reminder, ReminderId, reminder_from_row};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Au plus `limit` rappels manqués pas encore vus, le plus récent d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn unseen_missed_reminders(&self, limit: u32) -> Result<Vec<Reminder>, StorageError> {
        let sql = format!(
            "SELECT {REMINDER_COLUMNS} FROM reminders \
             WHERE state = 'missed' AND seen_at_ms IS NULL ORDER BY due_at_ms DESC, id DESC LIMIT ?1"
        );
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map([limit], |row| Ok(reminder_from_row(row)))?;
        rows.map(|row| row?).collect()
    }

    /// Nombre de rappels manqués pas encore vus.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn unseen_missed_count(&self) -> Result<u32, StorageError> {
        Ok(self.connection.query_row(
            "SELECT count(*) FROM reminders WHERE state = 'missed' AND seen_at_ms IS NULL",
            [],
            |row| row.get(0),
        )?)
    }

    /// Note vus les rappels manqués `ids`, d'un seul bloc. Un rappel déjà vu, absent ou qui n'est
    /// pas manqué est laissé tel quel.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ; rien n'est alors noté.
    pub fn mark_missed_seen(
        &mut self,
        ids: &[ReminderId],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let transaction = self.connection.transaction()?;
        for id in ids {
            transaction.execute(
                "UPDATE reminders SET seen_at_ms = ?2 \
                 WHERE id = ?1 AND state = 'missed' AND seen_at_ms IS NULL",
                params![id.as_i64(), to_millis(now)],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;
    use crate::connection;
    use crate::profile_store::tests::now;
    use crate::profile_store::{MIGRATIONS, ReminderDraft, ReminderState};

    fn add(store: &mut ProfileStore, text: &str, hours: i64, state: ReminderState) -> ReminderId {
        let draft = ReminderDraft {
            text: text.to_owned(),
            due_at: now() + SignedDuration::from_hours(hours),
        };
        let id = store.add_reminder(&draft, now()).expect("rappel ajouté");
        store
            .set_reminder_state(id, state, now())
            .expect("état noté");
        id
    }

    fn store() -> ProfileStore {
        ProfileStore::open_in_memory().expect("base ouverte")
    }

    fn unseen(store: &ProfileStore, limit: u32) -> Vec<ReminderId> {
        store
            .unseen_missed_reminders(limit)
            .expect("rappels lus")
            .into_iter()
            .map(|reminder| reminder.id)
            .collect()
    }

    #[test]
    fn should_list_latest_missed_first_when_several_unseen() {
        // Arrange
        let mut store = store();
        let first = add(&mut store, "thé", 1, ReminderState::Missed);
        let second = add(&mut store, "plantes", 2, ReminderState::Missed);

        // Act
        let listed = unseen(&store, 10);

        // Assert
        assert_eq!(listed, [second, first]);
    }

    #[test]
    fn should_leave_out_reminder_when_not_missed() {
        // Arrange
        let mut store = store();
        add(&mut store, "thé", 1, ReminderState::Notified);
        add(&mut store, "plantes", 2, ReminderState::Cancelled);

        // Act
        let listed = unseen(&store, 10);

        // Assert
        assert!(listed.is_empty());
    }

    #[test]
    fn should_count_every_unseen_reminder_when_list_is_limited() {
        // Arrange
        let mut store = store();
        add(&mut store, "thé", 1, ReminderState::Missed);
        add(&mut store, "plantes", 2, ReminderState::Missed);

        // Act
        let counts = (
            unseen(&store, 1).len(),
            store.unseen_missed_count().expect("compté"),
        );

        // Assert
        assert_eq!(counts, (1, 2));
    }

    #[test]
    fn should_keep_other_reminders_unseen_when_one_marked_seen() {
        // Arrange
        let mut store = store();
        let seen = add(&mut store, "thé", 1, ReminderState::Missed);
        let other = add(&mut store, "plantes", 2, ReminderState::Missed);

        // Act
        store.mark_missed_seen(&[seen], now()).expect("noté vu");

        // Assert
        assert_eq!(unseen(&store, 10), [other]);
    }

    #[test]
    fn should_still_show_reminder_when_marked_seen_before_being_missed() {
        // Arrange
        let mut store = store();
        let draft = ReminderDraft {
            text: "thé".to_owned(),
            due_at: now() + SignedDuration::from_hours(1),
        };
        let id = store.add_reminder(&draft, now()).expect("rappel ajouté");

        // Act
        store.mark_missed_seen(&[id], now()).expect("sans effet");

        // Assert
        store
            .set_reminder_state(id, ReminderState::Missed, now())
            .expect("manqué");
        assert_eq!(unseen(&store, 10), [id]);
    }

    #[test]
    fn should_show_missed_reminder_when_profile_migrated_from_v4() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("melvyn.sqlite");
        let old = connection::open_file(&path, &MIGRATIONS[..4]).expect("base v4");
        old.execute(
            "INSERT INTO reminders (text, due_at_ms, state, created_at_ms, updated_at_ms) \
             VALUES ('thé', 1000, 'missed', 0, 0)",
            [],
        )
        .expect("rappel v4");
        drop(old);

        // Act
        let connection = connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        assert_eq!(
            unseen(
                &ProfileStore {
                    connection,
                    owner: None
                },
                10
            ),
            [ReminderId::from_raw(1)]
        );
    }
}
