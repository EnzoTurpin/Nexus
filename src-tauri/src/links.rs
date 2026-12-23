//! Navigateur par défaut de Windows (ADR-0019), appelé seulement depuis Rust.

use nexus_session::{LinkError, LinkOpener};

/// Ouvre les adresses avec Windows.
pub struct WindowsBrowser;

impl LinkOpener for WindowsBrowser {
    fn open(&self, url: &str) -> Result<(), LinkError> {
        nexus_windows::open_link(url).map_err(|error| {
            tracing::warn!(%error, "adresse non ouverte");
            LinkError
        })
    }
}
