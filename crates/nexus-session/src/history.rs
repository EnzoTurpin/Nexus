//! Historique de la conversation ouverte du profil actif (étape 5c, décision D7).

use std::sync::Arc;

use crate::core::{AppCore, blocking, lock};
use crate::error::SessionError;
use crate::ipc::HistoryEntryDto;

/// Nombre de messages relus au déverrouillage : la fin de la conversation suffit à reprendre.
pub const HISTORY_LIMIT: usize = 200;

/// Longueur relue de chaque message, en caractères : la réponse reste sous quelques mégaoctets
/// même quand la conversation contient de très longs textes collés.
pub const HISTORY_ENTRY_MAX_CHARS: usize = 8_000;

impl AppCore {
    /// Les derniers messages de la conversation ouverte, du plus ancien au plus récent ; vide
    /// s'il n'y a pas encore de conversation.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn conversation_history(&self) -> Result<Vec<HistoryEntryDto>, SessionError> {
        let session = self.active().await?;
        let store = Arc::clone(&session.store);
        blocking(move || {
            let store = lock(&store)?;
            // Un verrouillage a pu fermer la session depuis qu'elle a été prise : rien n'est lu.
            if session.is_closed()? {
                return Err(SessionError::NoActiveProfile);
            }
            let Some(conversation) = store.current_conversation()? else {
                return Ok(Vec::new());
            };
            let entries =
                store.conversation_history(conversation, HISTORY_LIMIT, HISTORY_ENTRY_MAX_CHARS)?;
            Ok(entries
                .into_iter()
                .filter_map(HistoryEntryDto::from_entry)
                .collect())
        })
        .await
    }
}
