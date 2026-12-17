//! Source de l'heure courante.
//!
//! Le code métier ne lit jamais l'horloge système directement : il reçoit une [`Clock`], que les
//! tests remplacent par une [`FixedClock`] pour rester déterministes.

use jiff::Timestamp;

/// Fournit l'instant présent.
pub trait Clock: Send + Sync {
    /// Renvoie l'instant présent selon cette horloge.
    fn now(&self) -> Timestamp;
}

/// Horloge réelle, lue dans le système d'exploitation.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// Horloge arrêtée sur un instant choisi, pour les tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock {
    instant: Timestamp,
}

impl FixedClock {
    /// Crée une horloge qui renvoie toujours `instant`.
    #[must_use]
    pub const fn new(instant: Timestamp) -> Self {
        Self { instant }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.instant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instant(text: &str) -> Timestamp {
        text.parse().expect("instant de test valide")
    }

    #[test]
    fn should_return_the_configured_instant_when_using_a_fixed_clock() {
        // Arrange
        let expected = instant("2026-12-16T21:00:00Z");
        let clock = FixedClock::new(expected);

        // Act
        let now = clock.now();

        // Assert
        assert_eq!(now, expected);
    }

    #[test]
    fn should_return_the_same_instant_on_every_call_when_using_a_fixed_clock() {
        // Arrange
        let clock = FixedClock::new(instant("2026-12-16T21:00:00Z"));

        // Act
        let first = clock.now();
        let second = clock.now();

        // Assert
        assert_eq!(first, second);
    }

    #[test]
    fn should_return_a_recent_instant_when_using_the_system_clock() {
        // Arrange
        let project_start = instant("2026-12-16T00:00:00Z");

        // Act
        let now = SystemClock.now();

        // Assert
        assert!(now > project_start);
    }

    #[test]
    fn should_be_usable_as_a_shared_trait_object_when_injected() {
        // Arrange
        let expected = instant("2026-12-16T21:00:00Z");
        let clock: std::sync::Arc<dyn Clock> = std::sync::Arc::new(FixedClock::new(expected));

        // Act
        let now = clock.now();

        // Assert
        assert_eq!(now, expected);
    }
}
