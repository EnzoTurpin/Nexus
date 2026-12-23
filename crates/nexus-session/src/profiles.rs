//! Profils : liste, création, déverrouillage, réglages et PIN (ADR-0007, ADR-0013, ADR-0014).

use std::sync::Arc;

use nexus_agent::{SecretString, TurnSettings};
use nexus_core::{CapabilitySet, DisplayName, Profile, ProfileId, check_pin_format};
use nexus_storage::ProfileStore;
use secrecy::ExposeSecret;

use crate::core::{AppCore, blocking};
use crate::error::SessionError;
use crate::ipc::{
    ActiveProfile, PinResetDto, ProfileSettings, ProfileSettingsInput, ProfileSummary,
};

impl AppCore {
    /// Profils proposés à l'écran de choix.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si le registre échoue.
    pub async fn list_profiles(&self) -> Result<Vec<ProfileSummary>, SessionError> {
        self.with_registry(|registry| {
            registry
                .list()?
                .iter()
                .map(|profile| Ok(ProfileSummary::new(profile, registry.has_pin(&profile.id)?)))
                .collect()
        })
        .await
    }

    /// Crée un profil prudent, avec un PIN s'il est donné. Tout le monde peut en créer un
    /// (ADR-0014).
    ///
    /// # Errors
    ///
    /// Identifiant, nom ou PIN invalide, ou profil déjà existant.
    pub async fn create_profile(
        &self,
        id: &str,
        display_name: &str,
        pin: Option<SecretString>,
    ) -> Result<ProfileSummary, SessionError> {
        let id: ProfileId = id.parse()?;
        let display_name: DisplayName = display_name.parse()?;
        // Vérifié avant la création : un PIN refusé ne doit pas laisser un profil sans PIN.
        if let Some(pin) = &pin {
            check_pin_format(pin.expose_secret()).map_err(nexus_storage::StorageError::from)?;
        }
        let profile = Profile::new(id, display_name);
        let now = self.clock.now();
        self.with_registry(move |registry| {
            registry.create(&profile, now)?;
            if let Some(pin) = &pin {
                // Le profil vient d'être créé sans PIN : il se déverrouille sans code.
                let nexus_storage::PinCheck::Unlocked(unlocked) =
                    registry.verify_pin(&profile.id, "", now)?
                else {
                    return Err(SessionError::Internal);
                };
                registry.set_pin(&unlocked, pin.expose_secret())?;
            }
            Ok(ProfileSummary::new(&profile, pin.is_some()))
        })
        .await
    }

    /// Déverrouille `id` et en fait le profil actif ; la session précédente est fermée. Le
    /// verrou de la session est tenu de bout en bout : deux déverrouillages ne se croisent pas,
    /// et un échec laisse la session précédente ouverte.
    ///
    /// # Errors
    ///
    /// [`SessionError::PinRejected`] ou [`SessionError::PinLocked`], profil introuvable, base
    /// d'une version plus récente.
    pub async fn unlock_profile(
        &self,
        id: &str,
        pin: Option<SecretString>,
    ) -> Result<ActiveProfile, SessionError> {
        let id: ProfileId = id.parse()?;
        let unlocked = self.unlock_again(&id, pin).await?;
        let mut slot = self.session.lock().await;
        let data_dir = self.data_dir.clone();
        let store = blocking(move || Ok(ProfileStore::open(&data_dir, &unlocked)?)).await?;
        let (profile, active) = self.describe(&id).await?;
        let voiced = id.clone();
        let (voice, wake, speech) = self
            .with_registry(move |registry| {
                Ok((
                    registry.voice_enabled(&voiced)?,
                    registry.wake_enabled(&voiced)?,
                    registry.speech_settings(&voiced)?,
                ))
            })
            .await?;
        if let Some(previous) = slot.take() {
            self.close_and_sync(&previous).await?;
        }
        let session = Arc::new(self.new_session(id, store, TurnSettings::from(&profile), speech));
        session.listening.set_enabled(voice)?;
        session.waking.set_enabled(wake)?;
        self.adopt_alarms(&session).await;
        *slot = Some(session);
        drop(slot);
        tracing::info!("profil déverrouillé");
        Ok(active)
    }

    /// Verrouille le profil actif : le tour en cours est annulé, puis attendu.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn lock_profile(&self) -> Result<(), SessionError> {
        self.close_session().await?;
        tracing::info!("profil verrouillé");
        Ok(())
    }

    /// Profil actif, s'il y en a un.
    ///
    /// # Errors
    ///
    /// [`SessionError::Storage`] si le registre échoue.
    pub async fn active_profile(&self) -> Result<Option<ActiveProfile>, SessionError> {
        let Some(session) = self.session.lock().await.clone() else {
            return Ok(None);
        };
        Ok(Some(self.describe(&session.profile).await?.1))
    }

    /// Réglages du profil actif.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil actif.
    pub async fn profile_settings(&self) -> Result<ProfileSettings, SessionError> {
        let session = self.active().await?;
        self.settings_of(&session.profile).await
    }

    /// Remplace les réglages du profil actif, PIN redemandé. L'agent les applique dès sa
    /// requête suivante.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé, réglages invalides.
    pub async fn update_profile_settings(
        &self,
        pin: Option<SecretString>,
        input: ProfileSettingsInput,
    ) -> Result<ProfileSettings, SessionError> {
        let session = self.active().await?;
        let profile = input.into_profile(session.profile.clone())?;
        self.check_new_capabilities(&profile).await?;
        let unlocked = self.unlock_again(&session.profile, pin).await?;
        let settings = TurnSettings::from(&profile);
        self.with_registry(move |registry| Ok(registry.update_settings(&unlocked, &profile)?))
            .await?;
        session.settings.send_replace(settings);
        self.settings_of(&session.profile).await
    }

    /// Pose ou remplace le PIN du profil actif ; l'actuel est redemandé s'il y en a un.
    ///
    /// # Errors
    ///
    /// PIN actuel refusé, nouveau PIN mal formé.
    pub async fn set_pin(
        &self,
        current: Option<SecretString>,
        new: SecretString,
    ) -> Result<(), SessionError> {
        let session = self.active().await?;
        let unlocked = self.unlock_again(&session.profile, current).await?;
        self.with_registry(move |registry| Ok(registry.set_pin(&unlocked, new.expose_secret())?))
            .await
    }

    /// Retire le PIN du profil actif, PIN redemandé.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé.
    pub async fn clear_pin(&self, current: Option<SecretString>) -> Result<(), SessionError> {
        let session = self.active().await?;
        let unlocked = self.unlock_again(&session.profile, current).await?;
        self.with_registry(move |registry| Ok(registry.clear_pin(&unlocked)?))
            .await
    }

    /// Retire le PIN de l'autre profil `target`, PIN du profil actif redemandé. La trace reste
    /// visible pour `target` (ADR-0013).
    ///
    /// # Errors
    ///
    /// [`SessionError::CannotResetOwnPin`] si `target` est le profil actif, PIN refusé, profil
    /// introuvable.
    pub async fn reset_pin(
        &self,
        target: &str,
        pin: Option<SecretString>,
    ) -> Result<(), SessionError> {
        let session = self.active().await?;
        let target: ProfileId = target.parse()?;
        if target == session.profile {
            return Err(SessionError::CannotResetOwnPin);
        }
        let unlocked = self.unlock_again(&session.profile, pin).await?;
        let now = self.clock.now();
        self.with_registry(move |registry| Ok(registry.reset_pin(&unlocked, &target, now)?))
            .await?;
        tracing::info!("PIN d'un autre profil réinitialisé");
        Ok(())
    }

    /// Profil `id` et sa description pour l'interface.
    async fn describe(&self, id: &ProfileId) -> Result<(Profile, ActiveProfile), SessionError> {
        let id = id.clone();
        self.with_registry(move |registry| {
            let profile = registry.get(&id)?;
            let active = ActiveProfile {
                id: profile.id.as_str().to_owned(),
                display_name: profile.display_name.as_str().to_owned(),
                has_pin: registry.has_pin(&id)?,
                pin_resets: registry
                    .pin_resets(&id)?
                    .iter()
                    .map(PinResetDto::from)
                    .collect(),
            };
            Ok((profile, active))
        })
        .await
    }

    /// Refuse une capacité nouvellement consentie qu'aucun outil n'exerce encore : elle
    /// n'aurait aucun effet. Une capacité déjà consentie reste, ou se retire, librement. Ce
    /// contrôle précède celui du PIN : un réglage refusé ne coûte pas d'essai.
    async fn check_new_capabilities(&self, next: &Profile) -> Result<(), SessionError> {
        let id = next.id.clone();
        let previous = self
            .with_registry(move |registry| Ok(registry.get(&id)?))
            .await?;
        // Le registre n'est construit que si une capacité s'ajoute : retirer ou garder reste
        // toujours possible.
        if next
            .capabilities
            .iter()
            .all(|c| previous.capabilities.contains(c))
        {
            return Ok(());
        }
        let tooled = nexus_agent::tooled_capabilities()?;
        if adds_untooled(previous.capabilities, next.capabilities, tooled) {
            return Err(SessionError::UnavailableCapability);
        }
        Ok(())
    }

    async fn settings_of(&self, id: &ProfileId) -> Result<ProfileSettings, SessionError> {
        let id = id.clone();
        self.with_registry(move |registry| {
            let profile = registry.get(&id)?;
            let resets = registry.pin_resets(&id)?;
            Ok(ProfileSettings::new(
                &profile,
                registry.has_pin(&id)?,
                &resets,
            ))
        })
        .await
    }
}

/// Indique si `next` consent une capacité absente de `previous` et sans outil dans `tooled`.
fn adds_untooled(previous: CapabilitySet, next: CapabilitySet, tooled: CapabilitySet) -> bool {
    next.iter()
        .any(|capability| !previous.contains(capability) && !tooled.contains(capability))
}

#[cfg(test)]
mod tests {
    use nexus_core::Capability;

    use super::*;

    const TOOLED: CapabilitySet = CapabilitySet::empty().with(Capability::Memory);

    #[test]
    fn should_refuse_capability_when_added_without_tool() {
        // Arrange
        let previous = CapabilitySet::empty();
        let next = CapabilitySet::empty().with(Capability::Web);

        // Act
        let refused = adds_untooled(previous, next, TOOLED);

        // Assert
        assert!(refused);
    }

    #[test]
    fn should_accept_capability_when_already_granted_without_tool() {
        // Arrange
        let previous = CapabilitySet::empty().with(Capability::Web);
        let next = CapabilitySet::empty()
            .with(Capability::Web)
            .with(Capability::Memory);

        // Act
        let refused = adds_untooled(previous, next, TOOLED);

        // Assert
        assert!(!refused);
    }

    #[test]
    fn should_accept_removal_when_capability_has_no_tool() {
        // Arrange
        let previous = CapabilitySet::empty().with(Capability::Web);
        let next = CapabilitySet::empty();

        // Act
        let refused = adds_untooled(previous, next, TOOLED);

        // Assert
        assert!(!refused);
    }
}
