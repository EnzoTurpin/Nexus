//! Tâches du profil (ADR-0016) : un titre, une échéance civile facultative, et la date à laquelle
//! la tâche a été faite.
//!
//! Modifier et supprimer se font seulement si la tâche vaut encore ce qui a été montré à
//! l'utilisateur : ce qu'il a confirmé est ce qui change.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{OptionalExtension, Row, params};

use super::ProfileStore;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;

/// Identifiant d'une tâche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(i64);

impl TaskId {
    /// Identifiant tel que l'agent le transmet au modèle, puis le relit dans un appel d'outil.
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

/// Ce qu'on écrit d'une tâche : son titre et son échéance.
#[derive(Clone, PartialEq, Eq)]
pub struct TaskDraft {
    pub title: String,
    pub due: Option<Date>,
}

impl fmt::Debug for TaskDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TaskDraft")
            .field("due", &self.due)
            .finish_non_exhaustive()
    }
}

/// Tâche relue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub draft: TaskDraft,
    /// Instant où la tâche a été faite, `None` si elle reste à faire.
    pub done_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

/// Colonnes lues par [`task_from_row`], dans cet ordre.
pub(super) const TASK_COLUMNS: &str = "id, title, due_date, done_at_ms, created_at_ms";

/// Tâche d'une ligne qui porte [`TASK_COLUMNS`].
pub(super) fn task_from_row(row: &Row<'_>) -> Result<Task, StorageError> {
    let due: Option<String> = row.get(2)?;
    let done_ms: Option<i64> = row.get(3)?;
    Ok(Task {
        id: TaskId(row.get(0)?),
        draft: TaskDraft {
            title: row.get(1)?,
            due: due
                .map(|text| text.parse().map_err(|_| StorageError::CorruptValue))
                .transpose()?,
        },
        done_at: done_ms.map(from_millis).transpose()?,
        created_at: from_millis(row.get(4)?)?,
    })
}

impl ProfileStore {
    /// Tâche d'identifiant `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::TaskNotFound`] si aucune tâche ne porte cet identifiant.
    pub fn task(&self, id: TaskId) -> Result<Task, StorageError> {
        let sql = format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?1");
        self.connection
            .query_row(&sql, [id.0], |row| Ok(task_from_row(row)))
            .optional()?
            .ok_or(StorageError::TaskNotFound)?
    }

    /// Ajoute une tâche à faire.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyTask`] si le titre est vide.
    pub fn add_task(&mut self, draft: &TaskDraft, now: Timestamp) -> Result<TaskId, StorageError> {
        ensure_not_blank(&draft.title)?;
        self.connection.execute(
            "INSERT INTO tasks (title, due_date, created_at_ms, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?3)",
            params![draft.title, due_text(draft), to_millis(now)],
        )?;
        Ok(TaskId(self.connection.last_insert_rowid()))
    }

    /// Marque la tâche faite à `now`, ou de nouveau à faire si `done` est faux. Une tâche déjà
    /// faite garde sa première date de fin.
    ///
    /// # Errors
    ///
    /// [`StorageError::TaskNotFound`] si la tâche n'existe pas.
    pub fn set_task_done(
        &mut self,
        id: TaskId,
        done: bool,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let done_ms = done.then(|| to_millis(now));
        let changed = self.connection.execute(
            "UPDATE tasks SET done_at_ms = CASE WHEN ?2 IS NULL THEN NULL \
             ELSE coalesce(done_at_ms, ?2) END, updated_at_ms = ?3 WHERE id = ?1",
            params![id.0, done_ms, to_millis(now)],
        )?;
        if changed == 0 {
            return Err(StorageError::TaskNotFound);
        }
        Ok(())
    }

    /// Remplace le titre et l'échéance de la tâche `id` par `draft`, s'ils valent encore
    /// `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyTask`] si le titre est vide, [`StorageError::TaskChanged`] si la
    /// tâche a changé, [`StorageError::TaskNotFound`] si elle n'existe plus.
    pub fn update_task_if_unchanged(
        &mut self,
        id: TaskId,
        expected: &TaskDraft,
        draft: &TaskDraft,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        ensure_not_blank(&draft.title)?;
        self.ensure_task_unchanged(id, expected)?;
        self.connection.execute(
            "UPDATE tasks SET title = ?2, due_date = ?3, updated_at_ms = ?4 WHERE id = ?1",
            params![id.0, draft.title, due_text(draft), to_millis(now)],
        )?;
        Ok(())
    }

    /// Supprime la tâche `id`, si elle vaut encore `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::TaskChanged`] si la tâche a changé, [`StorageError::TaskNotFound`] si
    /// elle n'existe plus.
    pub fn delete_task_if_unchanged(
        &mut self,
        id: TaskId,
        expected: &TaskDraft,
    ) -> Result<(), StorageError> {
        self.ensure_task_unchanged(id, expected)?;
        self.connection
            .execute("DELETE FROM tasks WHERE id = ?1", [id.0])?;
        Ok(())
    }

    // `&mut self` garde la connexion pendant la lecture et l'écriture : rien ne peut s'intercaler.
    fn ensure_task_unchanged(&self, id: TaskId, expected: &TaskDraft) -> Result<(), StorageError> {
        if &self.task(id)?.draft != expected {
            return Err(StorageError::TaskChanged);
        }
        Ok(())
    }
}

fn due_text(draft: &TaskDraft) -> Option<String> {
    draft.due.map(|date| date.to_string())
}

fn ensure_not_blank(title: &str) -> Result<(), StorageError> {
    if title.trim().is_empty() {
        return Err(StorageError::EmptyTask);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::profile_store::tests::now;

    pub(crate) fn draft(title: &str, due: Option<Date>) -> TaskDraft {
        TaskDraft {
            title: title.to_owned(),
            due,
        }
    }

    pub(crate) fn store_with_task(title: &str) -> (ProfileStore, TaskId) {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store
            .add_task(&draft(title, Some(date(2026, 12, 24))), now())
            .expect("tâche ajoutée");
        (store, id)
    }

    #[test]
    fn should_read_title_and_due_date_when_task_added() {
        // Arrange
        let (store, id) = store_with_task("acheter le sapin");

        // Act
        let task = store.task(id).expect("tâche lue");

        // Assert
        assert_eq!(
            task.draft,
            draft("acheter le sapin", Some(date(2026, 12, 24)))
        );
    }

    #[test]
    fn should_keep_task_open_when_added() {
        // Arrange
        let (store, id) = store_with_task("sapin");

        // Act
        let task = store.task(id).expect("tâche lue");

        // Assert
        assert_eq!(task.done_at, None);
    }

    #[test]
    fn should_reject_task_when_title_blank() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.add_task(&draft(" ", None), now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyTask)));
    }

    #[test]
    fn should_mark_task_done_when_completed() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");

        // Act
        store.set_task_done(id, true, now()).expect("tâche faite");

        // Assert
        assert_eq!(store.task(id).expect("tâche lue").done_at, Some(now()));
    }

    #[test]
    fn should_keep_first_completion_date_when_marked_done_twice() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        store.set_task_done(id, true, now()).expect("tâche faite");
        let later = now() + jiff::SignedDuration::from_hours(1);

        // Act
        store.set_task_done(id, true, later).expect("tâche refaite");

        // Assert
        assert_eq!(store.task(id).expect("tâche lue").done_at, Some(now()));
    }

    #[test]
    fn should_not_reuse_id_when_last_task_deleted() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        let shown = store.task(id).expect("tâche lue").draft;
        store
            .delete_task_if_unchanged(id, &shown)
            .expect("tâche supprimée");

        // Act
        let next = store
            .add_task(&draft("autre", None), now())
            .expect("tâche ajoutée");

        // Assert
        assert_ne!(next, id);
    }

    #[test]
    fn should_reopen_task_when_marked_not_done() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        store.set_task_done(id, true, now()).expect("tâche faite");

        // Act
        store
            .set_task_done(id, false, now())
            .expect("tâche rouverte");

        // Assert
        assert_eq!(store.task(id).expect("tâche lue").done_at, None);
    }

    #[test]
    fn should_return_not_found_when_completing_missing_task() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.set_task_done(TaskId::from_raw(3), true, now());

        // Assert
        assert!(matches!(result, Err(StorageError::TaskNotFound)));
    }

    #[test]
    fn should_update_task_when_unchanged_since_shown() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        let shown = store.task(id).expect("tâche lue").draft;

        // Act
        store
            .update_task_if_unchanged(id, &shown, &draft("grand sapin", None), now())
            .expect("tâche modifiée");

        // Assert
        assert_eq!(
            store.task(id).expect("tâche lue").draft,
            draft("grand sapin", None)
        );
    }

    #[test]
    fn should_refuse_update_when_due_date_changed_since_shown() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        let shown = draft("sapin", Some(date(2026, 12, 25)));

        // Act
        let result = store.update_task_if_unchanged(id, &shown, &draft("x", None), now());

        // Assert
        assert!(matches!(result, Err(StorageError::TaskChanged)));
    }

    #[test]
    fn should_delete_task_when_unchanged_since_shown() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");
        let shown = store.task(id).expect("tâche lue").draft;

        // Act
        store
            .delete_task_if_unchanged(id, &shown)
            .expect("tâche supprimée");

        // Assert
        assert!(matches!(store.task(id), Err(StorageError::TaskNotFound)));
    }

    #[test]
    fn should_refuse_delete_when_title_changed_since_shown() {
        // Arrange
        let (mut store, id) = store_with_task("sapin");

        // Act
        let result = store.delete_task_if_unchanged(id, &draft("autre", Some(date(2026, 12, 24))));

        // Assert
        assert!(matches!(result, Err(StorageError::TaskChanged)));
    }

    #[test]
    fn should_hide_title_when_task_formatted_for_debug() {
        // Arrange
        let (store, id) = store_with_task("cadeau secret");

        // Act
        let shown = format!("{:?}", store.task(id).expect("tâche lue"));

        // Assert
        assert!(!shown.contains("secret"));
    }
}
