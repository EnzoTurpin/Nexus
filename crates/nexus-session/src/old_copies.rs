//! Effacement des copies faites avant une migration (ADR-0006) : NEXUS peut rester ouvert des
//! semaines, un passage au seul démarrage ne suffirait pas.

use std::time::{Duration, SystemTime};

use nexus_storage::remove_expired_copies;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;

const BETWEEN_SWEEPS: Duration = Duration::from_secs(60 * 60);

impl AppCore {
    /// Efface les copies trop anciennes, au lancement puis toutes les heures.
    pub async fn run_copy_sweeps(&self) {
        loop {
            if let Err(error) = self.sweep_copies().await {
                tracing::warn!(%error, "anciennes copies des bases non triées");
            }
            tokio::time::sleep(BETWEEN_SWEEPS).await;
        }
    }

    /// Un passage. L'heure est celle du système, comme la date des fichiers à laquelle elle se
    /// compare.
    async fn sweep_copies(&self) -> Result<(), SessionError> {
        let data_dir = self.data_dir.clone();
        blocking(move || Ok(remove_expired_copies(&data_dir, SystemTime::now())?)).await
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::*;
    use crate::test_support::harness;

    #[tokio::test]
    async fn should_remove_copy_when_it_is_old() {
        // Arrange
        let harness = harness();
        let copy = harness
            .core
            .data_dir
            .join("profiles.sqlite.avant-migration");
        File::create(&copy)
            .and_then(|file| file.set_modified(SystemTime::UNIX_EPOCH))
            .expect("copie ancienne");

        // Act
        harness.core.sweep_copies().await.expect("copies triées");

        // Assert
        assert!(!copy.exists());
    }
}
