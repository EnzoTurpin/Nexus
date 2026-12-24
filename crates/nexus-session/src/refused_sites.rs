//! Sites où le profil ouvert interdit à NEXUS d'agir au clavier et à la souris (ADR-0023, D7).

use std::collections::BTreeSet;
use std::sync::Arc;

use nexus_agent::site_name;
use secrecy::SecretString;

use crate::core::{AppCore, with_store};
use crate::error::SessionError;

/// Au-delà, la liste ne se relirait plus.
const MAX_SITES: usize = 200;

impl AppCore {
    /// Sites refusés par le profil ouvert, en plus des banques que NEXUS refuse toujours.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn refused_sites(&self) -> Result<Vec<String>, SessionError> {
        let session = self.active().await?;
        with_store(session, |store| Ok(store.refused_sites()?)).await
    }

    /// Remplace les sites refusés, PIN redemandé ; rend la liste gardée. Une adresse complète ne garde que son
    /// site. Une liste refusée ne coûte pas d'essai de PIN.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidSite`], PIN refusé ou verrouillé, ou stockage en échec.
    pub async fn set_refused_sites(
        &self,
        pin: Option<SecretString>,
        sites: Vec<String>,
    ) -> Result<Vec<String>, SessionError> {
        let session = self.active().await?;
        let sites = sites
            .iter()
            .map(|site| site_name(site).ok_or(SessionError::InvalidSite))
            .collect::<Result<BTreeSet<_>, _>>()?;
        if sites.len() > MAX_SITES {
            return Err(SessionError::InvalidSite);
        }
        let sites: Vec<String> = sites.into_iter().collect();
        let proof = self.unlock_again(&session.profile, pin).await?;
        let now = self.clock.now();
        let count = sites.len();
        let kept = with_store(Arc::clone(&session), move |store| {
            store.replace_refused_sites(&proof, &sites, now)?;
            Ok(store.refused_sites()?)
        })
        .await?;
        tracing::info!(count, "sites refusés changés");
        Ok(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{pin, unlocked_harness};

    fn list(sites: &[&str]) -> Vec<String> {
        sites.iter().map(|&site| site.to_owned()).collect()
    }

    #[tokio::test]
    async fn should_keep_only_site_names_when_addresses_are_given() {
        // Arrange
        let harness = unlocked_harness().await;
        let sites = list(&["https://www.b.fr/compte?id=1", " A.fr ", "b.fr"]);

        // Act
        let kept = harness.core.set_refused_sites(pin(), sites).await;

        // Assert
        assert_eq!(kept.expect("liste enregistrée"), list(&["a.fr", "b.fr"]));
        let read = harness.core.refused_sites().await;
        assert_eq!(read.expect("liste lue"), list(&["a.fr", "b.fr"]));
    }

    #[tokio::test]
    async fn should_change_nothing_when_a_name_is_not_a_site() {
        // Arrange
        let harness = unlocked_harness().await;

        // Act
        let refused = harness
            .core
            .set_refused_sites(pin(), list(&["a.fr", "ma banque"]))
            .await;

        // Assert
        assert!(matches!(refused, Err(SessionError::InvalidSite)));
        let read = harness.core.refused_sites().await;
        assert!(read.expect("liste lue").is_empty());
    }

    #[tokio::test]
    async fn should_refuse_when_list_is_too_long() {
        // Arrange
        let harness = unlocked_harness().await;
        let sites = (0..=MAX_SITES)
            .map(|rank| format!("site{rank}.fr"))
            .collect();

        // Act
        let refused = harness.core.set_refused_sites(pin(), sites).await;

        // Assert
        assert!(matches!(refused, Err(SessionError::InvalidSite)));
    }

    #[tokio::test]
    async fn should_change_nothing_when_pin_is_missing() {
        // Arrange
        let harness = unlocked_harness().await;

        // Act
        let refused = harness.core.set_refused_sites(None, list(&["a.fr"])).await;

        // Assert
        assert!(refused.is_err());
        let read = harness.core.refused_sites().await;
        assert!(read.expect("liste lue").is_empty());
    }
}
