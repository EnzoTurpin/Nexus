//! Politique de sécurité des actions (ADR-0009).
//!
//! [`decide`] croise le risque d'une action, la capacité dont elle relève, l'autonomie du profil et
//! ses capacités consenties. Aucun réglage ne permet d'exécuter une action sensible ou critique
//! sans confirmation : la fonction n'a pas de paramètre pour cela.
//!
//! Les `match` sont exhaustifs et les types ne sont pas `#[non_exhaustive]` : ajouter un niveau de
//! risque ou d'autonomie fait échouer la compilation tant que la table n'est pas revue.

use crate::capability::{Capability, CapabilitySet};

/// Risque d'une action, déclaré par l'outil qui l'exécute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RiskLevel {
    /// Ne change rien : lire un fichier, chercher sur le web.
    Read,
    /// Se défait facilement : créer une note, ouvrir une application.
    Reversible,
    /// Difficile à défaire ou visible par d'autres : envoyer, mettre à la corbeille, modifier.
    Sensitive,
    /// Irréversible ou à fort impact : supprimer définitivement, payer, désinstaller.
    Critical,
}

/// Autonomie choisie par un profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Autonomy {
    /// Toute action qui change quelque chose est confirmée.
    #[default]
    Cautious,
    /// Les actions réversibles passent sans confirmation.
    Free,
}

/// Suite à donner à une action.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decision {
    /// Exécuter sans demander.
    Allow,
    /// Demander à l'utilisateur et attendre sa réponse avant d'exécuter.
    Confirm,
    /// Ne pas exécuter : la capacité de l'action n'est pas consentie par le profil, seule cause
    /// de refus de cette politique.
    Deny,
}

/// Décide de la suite à donner à une action.
///
/// Une capacité non consentie est refusée avant tout autre critère, même pour une lecture.
pub fn decide(
    risk: RiskLevel,
    capability: Capability,
    autonomy: Autonomy,
    consented: CapabilitySet,
) -> Decision {
    if !consented.contains(capability) {
        return Decision::Deny;
    }
    match (risk, autonomy) {
        (RiskLevel::Read, Autonomy::Cautious | Autonomy::Free)
        | (RiskLevel::Reversible, Autonomy::Free) => Decision::Allow,
        (RiskLevel::Reversible, Autonomy::Cautious)
        | (RiskLevel::Sensitive | RiskLevel::Critical, Autonomy::Cautious | Autonomy::Free) => {
            Decision::Confirm
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPABILITY: Capability = Capability::Memory;

    fn consented() -> CapabilitySet {
        CapabilitySet::empty().with(CAPABILITY)
    }

    fn decide_consented(risk: RiskLevel, autonomy: Autonomy) -> Decision {
        decide(risk, CAPABILITY, autonomy, consented())
    }

    #[test]
    fn should_allow_read_when_cautious() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Read, Autonomy::Cautious);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Allow);
    }

    #[test]
    fn should_allow_read_when_free() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Read, Autonomy::Free);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Allow);
    }

    #[test]
    fn should_confirm_reversible_when_cautious() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Reversible, Autonomy::Cautious);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Confirm);
    }

    #[test]
    fn should_allow_reversible_when_free() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Reversible, Autonomy::Free);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Allow);
    }

    #[test]
    fn should_confirm_sensitive_when_cautious() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Sensitive, Autonomy::Cautious);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Confirm);
    }

    #[test]
    fn should_confirm_sensitive_when_free() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Sensitive, Autonomy::Free);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Confirm);
    }

    #[test]
    fn should_confirm_critical_when_cautious() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Critical, Autonomy::Cautious);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Confirm);
    }

    #[test]
    fn should_confirm_critical_when_free() {
        // Arrange
        let (risk, autonomy) = (RiskLevel::Critical, Autonomy::Free);

        // Act
        let decision = decide_consented(risk, autonomy);

        // Assert
        assert_eq!(decision, Decision::Confirm);
    }

    #[test]
    fn should_deny_read_when_capability_not_consented() {
        // Arrange
        let consented = CapabilitySet::new_profile_default();

        // Act
        let decision = decide(
            RiskLevel::Read,
            Capability::Screen,
            Autonomy::Free,
            consented,
        );

        // Assert
        assert_eq!(decision, Decision::Deny);
    }

    #[test]
    fn should_deny_critical_when_capability_not_consented() {
        // Arrange
        let consented = CapabilitySet::empty();

        // Act
        let decision = decide(
            RiskLevel::Critical,
            CAPABILITY,
            Autonomy::Cautious,
            consented,
        );

        // Assert
        assert_eq!(decision, Decision::Deny);
    }

    #[test]
    fn should_deny_reversible_in_free_mode_when_capability_not_consented() {
        // Arrange
        let consented = CapabilitySet::empty();

        // Act
        let decision = decide(RiskLevel::Reversible, CAPABILITY, Autonomy::Free, consented);

        // Assert
        assert_eq!(decision, Decision::Deny);
    }

    #[test]
    fn should_never_allow_sensitive_or_critical_when_any_autonomy_and_capability() {
        // Arrange
        let risks = [RiskLevel::Sensitive, RiskLevel::Critical];
        let autonomies = [Autonomy::Cautious, Autonomy::Free];
        let all = Capability::ALL
            .into_iter()
            .fold(CapabilitySet::empty(), CapabilitySet::with);

        // Act
        let decisions: Vec<Decision> = risks
            .into_iter()
            .flat_map(|risk| autonomies.map(|autonomy| (risk, autonomy)))
            .flat_map(|(risk, autonomy)| {
                Capability::ALL.map(|capability| decide(risk, capability, autonomy, all))
            })
            .collect();

        // Assert
        assert!(
            decisions
                .iter()
                .all(|decision| *decision != Decision::Allow)
        );
    }

    #[test]
    fn should_default_to_cautious_when_autonomy_is_not_chosen() {
        // Arrange
        let expected = Autonomy::Cautious;

        // Act
        let autonomy = Autonomy::default();

        // Assert
        assert_eq!(autonomy, expected);
    }
}
