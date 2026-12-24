//! Souvenirs du profil ouvert (ADR-0027) : les voir, les corriger, les oublier. Rien ne part chez Claude.

use std::sync::Arc;

use nexus_storage::{MemoryId, MemorySource, ProfileStore};

use crate::core::{AppCore, with_store};
use crate::error::SessionError;
use crate::ipc::{MemoryDto, memory_list};

/// Même limite que pour un souvenir écrit par Claude, en caractères.
const MAX_CHARS: usize = 1_000;

impl AppCore {
    /// Souvenirs du profil ouvert, du plus récemment écrit au plus ancien.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn memories(&self) -> Result<Vec<MemoryDto>, SessionError> {
        with_store(self.active().await?, listed).await
    }

    /// Remplace le texte du souvenir `id`, s'il vaut encore `shown`, le texte que la personne a sous
    /// les yeux.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidMemory`], souvenir changé ou disparu, pas de profil ouvert ou stockage
    /// en échec.
    pub async fn correct_memory(
        &self,
        id: i64,
        shown: String,
        content: String,
    ) -> Result<Vec<MemoryDto>, SessionError> {
        let session = self.active().await?;
        let content = validated(&content)?;
        let now = self.clock.now();
        // Le même texte reste celui de son auteur, avec sa marque.
        if content == shown {
            return self.memories().await;
        }
        let id = MemoryId::from_raw(id);
        let memories = with_store(Arc::clone(&session), move |store| {
            store.update_memory_if_unchanged(id, &shown, &content, MemorySource::USER, now)?;
            listed(store)
        })
        .await?;
        tracing::info!("souvenir corrigé dans les réglages");
        Ok(memories)
    }

    /// Oublie le souvenir `id`, s'il vaut encore `shown`.
    ///
    /// # Errors
    ///
    /// Souvenir changé ou disparu, pas de profil ouvert ou stockage en échec.
    pub async fn forget_memory(
        &self,
        id: i64,
        shown: String,
    ) -> Result<Vec<MemoryDto>, SessionError> {
        let memories = with_store(self.active().await?, move |store| {
            store.forget_if_unchanged(MemoryId::from_raw(id), &shown)?;
            listed(store)
        })
        .await?;
        tracing::info!("souvenir oublié dans les réglages");
        Ok(memories)
    }
}

fn listed(store: &mut ProfileStore) -> Result<Vec<MemoryDto>, SessionError> {
    Ok(memory_list(store.memories()?))
}

/// Texte d'un souvenir : une seule ligne, non vide et bornée.
fn validated(content: &str) -> Result<String, SessionError> {
    let content = content.trim();
    if content.is_empty()
        || content.chars().count() > MAX_CHARS
        || content.chars().any(char::is_control)
    {
        return Err(SessionError::InvalidMemory);
    }
    Ok(content.to_owned())
}
