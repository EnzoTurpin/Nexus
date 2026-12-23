//! Repères du jour montrés autour du noyau de l'interface (ADR-0020, D8).

use jiff::Timestamp;
use rusqlite::OptionalExtension as _;

use super::ProfileStore;
use super::reminders::{REMINDER_COLUMNS, Reminder, reminder_from_row};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Le prochain rappel en attente. Un rappel échu mais pas encore marqué n'en est plus un.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn next_reminder(&self, now: Timestamp) -> Result<Option<Reminder>, StorageError> {
        let sql = format!(
            "SELECT {REMINDER_COLUMNS} FROM reminders \
             WHERE state = 'pending' AND due_at_ms > ?1 ORDER BY due_at_ms, id LIMIT 1"
        );
        self.connection
            .query_row(&sql, [to_millis(now)], |row| Ok(reminder_from_row(row)))
            .optional()?
            .transpose()
    }

    /// Nombre de tâches à faire.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn open_task_count(&self) -> Result<u32, StorageError> {
        Ok(self.connection.query_row(
            "SELECT count(*) FROM tasks WHERE done_at_ms IS NULL",
            [],
            |row| row.get(0),
        )?)
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;
    use crate::profile_store::ReminderDraft;
    use crate::profile_store::tasks::tests::draft;
    use crate::profile_store::tests::now;

    fn store() -> ProfileStore {
        ProfileStore::open_in_memory().expect("base ouverte")
    }

    /// Programme un rappel `hours` heures après [`now`], posé deux heures avant.
    fn remind(store: &mut ProfileStore, text: &str, hours: i64) {
        let draft = ReminderDraft {
            text: text.to_owned(),
            due_at: now() + SignedDuration::from_hours(hours),
        };
        store
            .add_reminder(&draft, now() - SignedDuration::from_hours(2))
            .expect("rappel ajouté");
    }

    fn next(store: &ProfileStore) -> Option<String> {
        store
            .next_reminder(now())
            .expect("rappel lu")
            .map(|reminder| reminder.draft.text)
    }

    #[test]
    fn should_give_closest_reminder_when_several_pending() {
        // Arrange
        let mut store = store();
        remind(&mut store, "demain", 24);
        remind(&mut store, "ce soir", 3);

        // Act
        let next = next(&store);

        // Assert
        assert_eq!(next.as_deref(), Some("ce soir"));
    }

    #[test]
    fn should_skip_reminder_when_already_due() {
        // Arrange
        let mut store = store();
        remind(&mut store, "échu", -1);
        remind(&mut store, "ce soir", 3);

        // Act
        let next = next(&store);

        // Assert
        assert_eq!(next.as_deref(), Some("ce soir"));
    }

    #[test]
    fn should_give_no_reminder_when_none_pending() {
        // Arrange
        let store = store();

        // Act
        let next = next(&store);

        // Assert
        assert_eq!(next, None);
    }

    #[test]
    fn should_count_only_open_tasks_when_some_are_done() {
        // Arrange
        let mut store = store();
        let done = store
            .add_task(&draft("faite", None), now())
            .expect("ajoutée");
        store
            .add_task(&draft("à faire", None), now())
            .expect("ajoutée");
        store.set_task_done(done, true, now()).expect("faite");

        // Act
        let count = store.open_task_count().expect("tâches comptées");

        // Assert
        assert_eq!(count, 1);
    }
}
