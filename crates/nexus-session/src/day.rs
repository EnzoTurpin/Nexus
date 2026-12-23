//! Repères du jour du profil ouvert (ADR-0020, D8).

use nexus_storage::TaskFilter;

use crate::core::{AppCore, with_store};
use crate::error::SessionError;
use crate::ipc::DaySummaryDto;

impl AppCore {
    /// Prochain rappel et tâches à faire du profil ouvert.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn day_summary(&self) -> Result<DaySummaryDto, SessionError> {
        let now = self.clock.now();
        with_store(self.active().await?, move |store| {
            // Les tâches à faire viennent par échéance : la première a la plus proche, ou aucune.
            let first = store.tasks(TaskFilter::Open, 1)?.into_iter().next();
            Ok(DaySummaryDto {
                next_reminder: store.next_reminder(now)?.map(Into::into),
                open_tasks: store.open_task_count()?,
                next_task_due: first
                    .and_then(|task| task.draft.due)
                    .map(|due| due.to_string()),
            })
        })
        .await
    }
}
