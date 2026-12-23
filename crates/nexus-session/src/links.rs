//! Ouvrir une adresse du web dans le navigateur (ADR-0019) : seulement une adresse trouvée par une
//! recherche de la conversation ouverte, ou dont NEXUS y a lu la page.

use std::sync::Arc;

use crate::core::{AppCore, blocking, lock};
use crate::error::SessionError;

/// Le système n'a pas ouvert l'adresse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("adresse non ouverte")]
pub struct LinkError;

/// Navigateur de l'utilisateur.
pub trait LinkOpener: Send + Sync {
    /// Ouvre `url` ; l'appel bloque.
    ///
    /// # Errors
    ///
    /// [`LinkError`] si le système refuse.
    fn open(&self, url: &str) -> Result<(), LinkError>;
}

impl AppCore {
    /// Ouvre `url`, si la conversation ouverte la connaît telle quelle : trouvée par une recherche, ou page lue.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, [`SessionError::UnknownLink`]
    /// pour une autre adresse, [`SessionError::Link`] si le système ne l'ouvre pas.
    pub async fn open_link(
        &self,
        opener: Arc<dyn LinkOpener>,
        url: String,
    ) -> Result<(), SessionError> {
        let session = self.active().await?;
        let store = Arc::clone(&session.store);
        blocking(move || {
            let is_known = {
                let store = lock(&store)?;
                if session.is_closed()? {
                    return Err(SessionError::NoActiveProfile);
                }
                store.is_web_source(&url)?
            };
            if !is_known {
                return Err(SessionError::UnknownLink);
            }
            Ok(opener.open(&url)?)
        })
        .await
    }
}
