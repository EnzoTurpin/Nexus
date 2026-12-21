//! Liste des tâches : à faire d'abord par échéance, ou faites, des plus récentes aux plus
//! anciennes.

use rusqlite::params;

use super::ProfileStore;
use super::tasks::{TASK_COLUMNS, Task, task_from_row};
use crate::error::StorageError;

/// Tâches à lister.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskFilter {
    /// À faire, la plus proche échéance d'abord, celles sans échéance à la fin.
    Open,
    /// Faites, la plus récente d'abord.
    Done,
    /// Toutes : les tâches à faire, puis les faites.
    All,
}

impl TaskFilter {
    const fn clause(self) -> &'static str {
        match self {
            Self::Open => "WHERE done_at_ms IS NULL ORDER BY due_date IS NULL, due_date, id",
            Self::Done => "WHERE done_at_ms IS NOT NULL ORDER BY done_at_ms DESC, id DESC",
            Self::All => {
                "ORDER BY done_at_ms IS NOT NULL, due_date IS NULL, due_date, done_at_ms DESC, id"
            }
        }
    }
}

impl ProfileStore {
    /// Au plus `limit` tâches choisies par `filter`.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn tasks(&self, filter: TaskFilter, limit: u32) -> Result<Vec<Task>, StorageError> {
        let sql = format!(
            "SELECT {TASK_COLUMNS} FROM tasks {} LIMIT ?1",
            filter.clause()
        );
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map(params![i64::from(limit)], |row| Ok(task_from_row(row)))?;
        rows.map(|row| row?).collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::profile_store::tasks::tests::draft;
    use crate::profile_store::tests::now;

    /// Base avec « sans date », « Noël » (24/12) et « lundi » (21/12), puis « Noël » faite.
    fn store() -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store
            .add_task(&draft("sans date", None), now())
            .expect("ajoutée");
        let christmas = store
            .add_task(&draft("Noël", Some(date(2026, 12, 24))), now())
            .expect("ajoutée");
        store
            .add_task(&draft("lundi", Some(date(2026, 12, 21))), now())
            .expect("ajoutée");
        store.set_task_done(christmas, true, now()).expect("faite");
        store
    }

    fn titles(store: &ProfileStore, filter: TaskFilter) -> Vec<String> {
        store
            .tasks(filter, 10)
            .expect("tâches lues")
            .into_iter()
            .map(|task| task.draft.title)
            .collect()
    }

    #[test]
    fn should_list_open_tasks_by_due_date_when_filtering_open() {
        // Arrange
        let store = store();

        // Act
        let listed = titles(&store, TaskFilter::Open);

        // Assert
        assert_eq!(listed, ["lundi", "sans date"]);
    }

    #[test]
    fn should_list_done_tasks_only_when_filtering_done() {
        // Arrange
        let store = store();

        // Act
        let listed = titles(&store, TaskFilter::Done);

        // Assert
        assert_eq!(listed, ["Noël"]);
    }

    #[test]
    fn should_list_open_tasks_before_done_ones_when_listing_all() {
        // Arrange
        let store = store();

        // Act
        let listed = titles(&store, TaskFilter::All);

        // Assert
        assert_eq!(listed, ["lundi", "sans date", "Noël"]);
    }

    #[test]
    fn should_stop_at_limit_when_listing() {
        // Arrange
        let store = store();

        // Act
        let listed = store.tasks(TaskFilter::All, 1).expect("tâches lues");

        // Assert
        assert_eq!(listed.len(), 1);
    }
}
