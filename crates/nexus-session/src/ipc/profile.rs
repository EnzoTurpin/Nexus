//! Profils, réglages, clé d'API et issue d'un tour, côté interface.

use nexus_agent::TurnOutcome;
use nexus_core::{Autonomy, CapabilitySet, DisplayName, MicroUsd, Profile, ProfileId};
use nexus_storage::PinReset;
use serde::{Deserialize, Serialize};

use super::{capability_from_name, capability_name};
use crate::error::SessionError;

/// Profil proposé à l'écran de choix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: String,
    pub display_name: String,
    pub has_pin: bool,
}

impl ProfileSummary {
    pub(crate) fn new(profile: &Profile, has_pin: bool) -> Self {
        Self {
            id: profile.id.as_str().to_owned(),
            display_name: profile.display_name.as_str().to_owned(),
            has_pin,
        }
    }
}

/// Trace d'une réinitialisation du PIN, montrée au profil concerné (ADR-0013).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResetDto {
    pub reset_by: String,
    /// Instant RFC 3339, en UTC.
    pub at: String,
}

impl From<&PinReset> for PinResetDto {
    fn from(reset: &PinReset) -> Self {
        Self {
            reset_by: reset.reset_by.as_str().to_owned(),
            at: reset.at.to_string(),
        }
    }
}

/// Profil déverrouillé, avec les réinitialisations de son PIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveProfile {
    pub id: String,
    pub display_name: String,
    pub has_pin: bool,
    /// De la plus récente à la plus ancienne.
    pub pin_resets: Vec<PinResetDto>,
}

/// Réglages du profil actif.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSettings {
    pub display_name: String,
    /// `cautious` ou `free`.
    pub autonomy: &'static str,
    pub capabilities: Vec<&'static str>,
    pub monthly_budget_micros: Option<u64>,
    pub has_pin: bool,
    /// De la plus récente à la plus ancienne.
    pub pin_resets: Vec<PinResetDto>,
}

impl ProfileSettings {
    pub(crate) fn new(profile: &Profile, has_pin: bool, resets: &[PinReset]) -> Self {
        Self {
            display_name: profile.display_name.as_str().to_owned(),
            autonomy: profile.autonomy.as_str(),
            capabilities: profile.capabilities.iter().map(capability_name).collect(),
            monthly_budget_micros: profile.monthly_budget.map(MicroUsd::as_micros),
            has_pin,
            pin_resets: resets.iter().map(PinResetDto::from).collect(),
        }
    }
}

/// Réglages envoyés par l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileSettingsInput {
    pub display_name: String,
    pub autonomy: String,
    pub capabilities: Vec<String>,
    pub monthly_budget_micros: Option<u64>,
}

impl ProfileSettingsInput {
    /// Profil `id` avec ces réglages, validés.
    ///
    /// # Errors
    ///
    /// Un nom, une autonomie, une capacité ou un budget invalide.
    pub fn into_profile(self, id: ProfileId) -> Result<Profile, SessionError> {
        let display_name: DisplayName = self.display_name.parse()?;
        let autonomy: Autonomy = self
            .autonomy
            .parse()
            .map_err(|_| SessionError::UnknownAutonomy)?;
        let capabilities = self
            .capabilities
            .iter()
            .try_fold(CapabilitySet::empty(), |set, name| {
                Ok::<_, SessionError>(set.with(capability_from_name(name)?))
            })?;
        Ok(Profile {
            id,
            display_name,
            autonomy,
            capabilities,
            monthly_budget: checked_budget(self.monthly_budget_micros)?,
        })
    }
}

/// Plus petit budget mensuel : 0,01 $.
const MIN_BUDGET_MICROS: u64 = 10_000;
/// Plus grand budget mensuel : 99 999,99 $, le plus grand montant que l'interface sait saisir.
const MAX_BUDGET_MICROS: u64 = 99_999_990_000;

/// Budget sans plafond (`None`), ou compris entre 0,01 $ et 99 999,99 $ : un budget nul
/// bloquerait tout envoi, un budget démesuré ne protégerait plus de rien.
fn checked_budget(micros: Option<u64>) -> Result<Option<MicroUsd>, SessionError> {
    match micros {
        Some(micros) if !(MIN_BUDGET_MICROS..=MAX_BUDGET_MICROS).contains(&micros) => {
            Err(SessionError::InvalidBudget)
        }
        micros => Ok(micros.map(MicroUsd::from_micros)),
    }
}

/// Présence de la clé d'API ; la clé elle-même n'est jamais renvoyée (ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyStatus {
    pub configured: bool,
}

/// Démarrage avec Windows, tel que Windows le rapporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    /// Faux quand NEXUS n'est pas installé : le réglage n'a alors pas d'effet.
    pub available: bool,
    pub enabled: bool,
}

/// Issue d'un tour terminé sans erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnOutcomeDto {
    Completed,
    Truncated,
    Refused,
    Cancelled,
    ToolLimitReached,
    TaskCapReached,
    RoutineCapReached,
    RoutineRefused,
}

impl From<TurnOutcome> for TurnOutcomeDto {
    fn from(outcome: TurnOutcome) -> Self {
        match outcome {
            TurnOutcome::Completed => Self::Completed,
            TurnOutcome::Truncated => Self::Truncated,
            TurnOutcome::Refused => Self::Refused,
            TurnOutcome::Cancelled => Self::Cancelled,
            TurnOutcome::ToolLimitReached => Self::ToolLimitReached,
            TurnOutcome::TaskCapReached => Self::TaskCapReached,
            TurnOutcome::RoutineCapReached => Self::RoutineCapReached,
            TurnOutcome::RoutineRefused => Self::RoutineRefused,
        }
    }
}

#[cfg(test)]
mod tests {
    use nexus_core::Capability;
    use serde_json::json;

    use super::*;

    fn melvyn() -> ProfileId {
        "melvyn".parse().expect("identifiant valide")
    }

    fn input(autonomy: &str, capabilities: &[&str]) -> ProfileSettingsInput {
        ProfileSettingsInput {
            display_name: "Melvyn".to_owned(),
            autonomy: autonomy.to_owned(),
            capabilities: capabilities.iter().map(|name| (*name).to_owned()).collect(),
            monthly_budget_micros: Some(5_000_000),
        }
    }

    #[test]
    fn should_build_profile_when_settings_valid() {
        // Arrange
        let settings = input("free", &["memory"]);

        // Act
        let profile = settings.into_profile(melvyn()).expect("réglages valides");

        // Assert
        assert_eq!(
            (
                profile.autonomy,
                profile.capabilities,
                profile.monthly_budget
            ),
            (
                Autonomy::Free,
                CapabilitySet::empty().with(Capability::Memory),
                Some(MicroUsd::from_micros(5_000_000))
            )
        );
    }

    fn with_budget(micros: Option<u64>) -> ProfileSettingsInput {
        ProfileSettingsInput {
            monthly_budget_micros: micros,
            ..input("free", &[])
        }
    }

    #[test]
    fn should_accept_budget_when_at_either_bound() {
        // Arrange
        let bounds = [Some(10_000), Some(99_999_990_000), None];

        // Act
        let budgets: Vec<_> = bounds
            .map(|micros| {
                with_budget(micros)
                    .into_profile(melvyn())
                    .map(|p| p.monthly_budget)
            })
            .into_iter()
            .collect::<Result<_, _>>()
            .expect("budgets acceptés");

        // Assert
        assert_eq!(
            budgets,
            [
                Some(MicroUsd::from_micros(10_000)),
                Some(MicroUsd::from_micros(99_999_990_000)),
                None
            ]
        );
    }

    #[test]
    fn should_reject_budget_when_out_of_bounds() {
        // Arrange
        let outside = [0, 9_999, 99_999_990_001, u64::MAX];

        // Act
        let refused = outside.map(|micros| with_budget(Some(micros)).into_profile(melvyn()));

        // Assert
        assert!(
            refused
                .iter()
                .all(|result| matches!(result, Err(SessionError::InvalidBudget)))
        );
    }

    #[test]
    fn should_reject_settings_when_autonomy_unknown() {
        // Arrange
        let settings = input("reckless", &[]);

        // Act
        let profile = settings.into_profile(melvyn());

        // Assert
        assert!(matches!(profile, Err(SessionError::UnknownAutonomy)));
    }

    #[test]
    fn should_reject_settings_when_field_unknown() {
        // Arrange
        let sent = json!({
            "displayName": "Melvyn", "autonomy": "free", "capabilities": [],
            "monthlyBudgetMicros": null, "pin": "1234"
        });

        // Act
        let parsed = serde_json::from_value::<ProfileSettingsInput>(sent);

        // Assert
        assert!(parsed.is_err());
    }

    #[test]
    fn should_serialize_settings_in_camel_case_when_sent() {
        // Arrange
        let mut profile = Profile::new(melvyn(), "Melvyn".parse().expect("nom valide"));
        profile.capabilities = CapabilitySet::empty().with(Capability::Memory);
        let settings = ProfileSettings::new(&profile, true, &[]);

        // Act
        let sent = serde_json::to_value(settings).expect("réglages sérialisés");

        // Assert
        assert_eq!(
            sent,
            json!({
                "displayName": "Melvyn", "autonomy": "cautious", "capabilities": ["memory"],
                "monthlyBudgetMicros": null, "hasPin": true, "pinResets": []
            })
        );
    }
}
