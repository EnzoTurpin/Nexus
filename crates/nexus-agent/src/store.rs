//! Accès au stockage du profil depuis le code asynchrone.
//!
//! SQLite bloque : chaque appel part sur un fil dédié (`spawn_blocking`) pour ne pas figer le
//! moteur asynchrone de l'interface.

use std::sync::{Arc, Mutex};

use nexus_storage::ProfileStore;

use crate::error::AgentError;

/// Stockage du profil, partagé entre l'agent et l'application.
#[derive(Clone)]
pub(crate) struct SharedStore(Arc<Mutex<ProfileStore>>);

impl SharedStore {
    pub(crate) const fn new(store: Arc<Mutex<ProfileStore>>) -> Self {
        Self(store)
    }

    /// Exécute `operation` sur le stockage, hors du fil asynchrone.
    pub(crate) async fn run<T, E, F>(&self, operation: F) -> Result<T, AgentError>
    where
        T: Send + 'static,
        AgentError: From<E>,
        F: FnOnce(&mut ProfileStore) -> Result<T, E> + Send + 'static,
    {
        let store = Arc::clone(&self.0);
        let joined = tokio::task::spawn_blocking(move || {
            let mut guard = store.lock().map_err(|_| AgentError::StoreUnavailable)?;
            operation(&mut guard).map_err(AgentError::from)
        })
        .await;
        joined.map_err(|_| AgentError::StoreUnavailable)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> SharedStore {
        let store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        SharedStore::new(Arc::new(Mutex::new(store)))
    }

    #[tokio::test]
    async fn should_return_operation_result_when_store_is_available() {
        // Arrange
        let store = shared();

        // Act
        let current = store.run(|store| store.current_conversation()).await;

        // Assert
        assert!(matches!(current, Ok(None)));
    }

    #[tokio::test]
    async fn should_report_unavailable_store_when_lock_is_poisoned() {
        // Arrange
        let store = shared();
        let poisoner = store.clone();
        let panicked = std::thread::spawn(move || {
            let _guard = poisoner.0.lock().expect("verrou libre");
            panic!("panique volontaire pour empoisonner le verrou");
        })
        .join();

        // Act
        let result = store.run(|store| store.current_conversation()).await;

        // Assert
        assert!(panicked.is_err());
        assert!(matches!(result, Err(AgentError::StoreUnavailable)));
    }
}
