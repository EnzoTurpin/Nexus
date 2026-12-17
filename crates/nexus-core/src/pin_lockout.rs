//! Verrouillage après des erreurs de PIN (ADR-0007).
//!
//! Les cinq premiers essais sont libres. À partir du cinquième échec consécutif, il faut attendre
//! 30 secondes, puis deux fois plus à chaque nouvel échec, jusqu'à une heure. Le compteur ne
//! revient à zéro qu'après un PIN correct : attendre ne suffit pas à retrouver des essais libres.
//! L'appelant lit l'heure sur sa [`Clock`](crate::Clock) et la passe en `now`.
//!
//! Limite assumée (ADR-0010) : le verrou suit l'horloge de Windows. Avancer l'horloge le lève ; si
//! elle recule, même d'une seconde, le délai complet repart. Il protège contre l'autre profil qui
//! essaie des PIN au hasard, pas contre quelqu'un qui modifie l'heure du système.

use jiff::{SignedDuration, Timestamp};

/// Nombre d'échecs consécutifs tolérés avant le premier délai.
pub const PIN_FREE_ATTEMPTS: u32 = 5;
/// Délai imposé au premier verrouillage.
pub const PIN_BASE_DELAY: SignedDuration = SignedDuration::from_secs(30);
/// Délai maximal entre deux essais.
pub const PIN_MAX_DELAY: SignedDuration = SignedDuration::from_secs(3600);

/// Doublements au-delà desquels un `i64` déborderait ; le délai est plafonné bien avant.
const MAX_SHIFT: u32 = 62;

/// Échecs consécutifs d'un profil et instant du dernier, enregistrés ensemble.
///
/// Les deux valeurs vont de pair : un compteur sans instant n'est pas représentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinFailures {
    /// Nombre d'échecs depuis le dernier PIN correct.
    pub consecutive: u32,
    /// Instant du dernier échec.
    pub last: Timestamp,
}

/// Possibilité de saisir un PIN maintenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinAttempt {
    /// Un essai est possible.
    Allowed,
    /// Aucun essai avant la fin de cette durée.
    LockedFor(SignedDuration),
}

/// Délai imposé après `consecutive_failures` échecs consécutifs.
#[must_use]
pub fn pin_lockout_delay(consecutive_failures: u32) -> SignedDuration {
    let Some(excess) = consecutive_failures.checked_sub(PIN_FREE_ATTEMPTS) else {
        return SignedDuration::ZERO;
    };
    let factor = 1_i64 << excess.min(MAX_SHIFT);
    let seconds = PIN_BASE_DELAY.as_secs().saturating_mul(factor);
    SignedDuration::from_secs(seconds.min(PIN_MAX_DELAY.as_secs()))
}

/// Indique si un essai est possible à l'instant `now`, `failures` valant `None` sans échec.
///
/// Si l'horloge a reculé depuis le dernier échec, le délai complet s'applique de nouveau.
#[must_use]
pub fn pin_attempt(failures: Option<PinFailures>, now: Timestamp) -> PinAttempt {
    let Some(failures) = failures else {
        return PinAttempt::Allowed;
    };
    let delay = pin_lockout_delay(failures.consecutive);
    if delay.is_zero() {
        return PinAttempt::Allowed;
    }
    let elapsed = now.duration_since(failures.last);
    if elapsed.is_negative() {
        return PinAttempt::LockedFor(delay);
    }
    let remaining = delay.saturating_sub(elapsed);
    if remaining.is_positive() {
        PinAttempt::LockedFor(remaining)
    } else {
        PinAttempt::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instant(text: &str) -> Timestamp {
        text.parse().expect("instant de test valide")
    }

    const fn failures(consecutive: u32, last: Timestamp) -> PinFailures {
        PinFailures { consecutive, last }
    }

    #[test]
    fn should_have_no_delay_when_no_failure() {
        // Arrange
        let failures = 0;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, SignedDuration::ZERO);
    }

    #[test]
    fn should_have_no_delay_when_four_failures() {
        // Arrange
        let failures = 4;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, SignedDuration::ZERO);
    }

    #[test]
    fn should_wait_30_seconds_when_five_failures() {
        // Arrange
        let failures = 5;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, SignedDuration::from_secs(30));
    }

    #[test]
    fn should_wait_60_seconds_when_six_failures() {
        // Arrange
        let failures = 6;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, SignedDuration::from_secs(60));
    }

    #[test]
    fn should_wait_1920_seconds_when_eleven_failures() {
        // Arrange
        let failures = 11;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, SignedDuration::from_secs(1920));
    }

    #[test]
    fn should_cap_delay_at_one_hour_when_twelve_failures() {
        // Arrange
        let failures = 12;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, PIN_MAX_DELAY);
    }

    #[test]
    fn should_cap_delay_at_one_hour_when_failures_reach_max() {
        // Arrange
        let failures = u32::MAX;

        // Act
        let delay = pin_lockout_delay(failures);

        // Assert
        assert_eq!(delay, PIN_MAX_DELAY);
    }

    #[test]
    fn should_allow_attempt_when_no_failure_recorded() {
        // Arrange
        let now = instant("2026-12-17T20:00:00Z");

        // Act
        let attempt = pin_attempt(None, now);

        // Assert
        assert_eq!(attempt, PinAttempt::Allowed);
    }

    #[test]
    fn should_allow_attempt_when_below_threshold() {
        // Arrange
        let now = instant("2026-12-17T20:00:00Z");

        // Act
        let attempt = pin_attempt(Some(failures(4, now)), now);

        // Assert
        assert_eq!(attempt, PinAttempt::Allowed);
    }

    #[test]
    fn should_lock_for_remaining_time_when_delay_not_elapsed() {
        // Arrange
        let last_failure = instant("2026-12-17T20:00:00Z");
        let now = instant("2026-12-17T20:00:10Z");

        // Act
        let attempt = pin_attempt(Some(failures(5, last_failure)), now);

        // Assert
        assert_eq!(
            attempt,
            PinAttempt::LockedFor(SignedDuration::from_secs(20))
        );
    }

    #[test]
    fn should_allow_attempt_when_delay_exactly_elapsed() {
        // Arrange
        let last_failure = instant("2026-12-17T20:00:00Z");
        let now = instant("2026-12-17T20:00:30Z");

        // Act
        let attempt = pin_attempt(Some(failures(5, last_failure)), now);

        // Assert
        assert_eq!(attempt, PinAttempt::Allowed);
    }

    #[test]
    fn should_lock_for_full_delay_when_clock_went_backwards() {
        // Arrange
        let last_failure = instant("2026-12-17T20:00:00Z");
        let now = instant("2026-12-17T19:00:00Z");

        // Act
        let attempt = pin_attempt(Some(failures(5, last_failure)), now);

        // Assert
        assert_eq!(attempt, PinAttempt::LockedFor(PIN_BASE_DELAY));
    }

    #[test]
    fn should_allow_attempt_when_failure_count_is_zero() {
        // Arrange
        let now = instant("2026-12-17T20:00:00Z");

        // Act
        let attempt = pin_attempt(Some(failures(0, now)), now);

        // Assert
        assert_eq!(attempt, PinAttempt::Allowed);
    }

    #[test]
    fn should_lock_for_remaining_time_when_delay_is_one_hour() {
        // Arrange
        let last_failure = instant("2026-12-17T20:00:00Z");
        let now = instant("2026-12-17T20:59:00Z");

        // Act
        let attempt = pin_attempt(Some(failures(12, last_failure)), now);

        // Assert
        assert_eq!(
            attempt,
            PinAttempt::LockedFor(SignedDuration::from_secs(60))
        );
    }
}
