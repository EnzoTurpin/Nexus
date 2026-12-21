//! Heure légale de Paris, fuseau de référence de NEXUS (ADR-0012).
//!
//! Le fuseau est intégré à la compilation (feature `static` de jiff) : la conversion ne peut pas
//! échouer et donne le même résultat sous Windows et sous Linux. Ses règles sont celles de la
//! version de jiff ; une mise à jour de jiff suffit à suivre un changement de l'heure légale.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{self, AmbiguousOffset, TimeZone};

static PARIS: TimeZone = tz::get!("Europe/Paris");

/// Date et heure locales de Paris à l'instant donné.
#[must_use]
pub fn paris_time(instant: Timestamp) -> DateTime {
    PARIS.to_datetime(instant)
}

/// Heure de Paris qui ne désigne aucun instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParisTimeError {
    /// L'heure est sautée au passage à l'heure d'été.
    #[error("cette heure n'existe pas à Paris (passage à l'heure d'été)")]
    Skipped,
    /// L'heure sort des instants représentables.
    #[error("heure hors des dates prises en charge")]
    OutOfRange,
}

/// Instant désigné par une heure locale de Paris (ADR-0016, D3). Une heure sautée au passage à
/// l'heure d'été est refusée ; une heure répétée au passage à l'heure d'hiver prend sa première
/// occurrence, pour qu'un rappel sonne plutôt trop tôt que trop tard.
///
/// # Errors
///
/// [`ParisTimeError::Skipped`] pour une heure sautée, [`ParisTimeError::OutOfRange`] hors des
/// instants représentables.
pub fn paris_instant(local: DateTime) -> Result<Timestamp, ParisTimeError> {
    let ambiguous = PARIS.to_ambiguous_timestamp(local);
    if matches!(ambiguous.offset(), AmbiguousOffset::Gap { .. }) {
        return Err(ParisTimeError::Skipped);
    }
    ambiguous.earlier().map_err(|_| ParisTimeError::OutOfRange)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn should_give_utc_instant_when_local_time_is_ordinary() {
        // Arrange
        let local = date(2026, 12, 24).at(9, 0, 0, 0);

        // Act
        let instant = paris_instant(local);

        // Assert
        assert_eq!(
            instant,
            Ok("2026-12-24T08:00:00Z".parse().expect("instant valide"))
        );
    }

    #[test]
    fn should_refuse_time_when_skipped_by_summer_change() {
        // Arrange
        let local = date(2027, 3, 28).at(2, 30, 0, 0);

        // Act
        let instant = paris_instant(local);

        // Assert
        assert_eq!(instant, Err(ParisTimeError::Skipped));
    }

    #[test]
    fn should_accept_time_when_summer_change_is_over() {
        // Arrange
        let local = date(2027, 3, 28).at(3, 0, 0, 0);

        // Act
        let instant = paris_instant(local);

        // Assert
        assert_eq!(
            instant,
            Ok("2027-03-28T01:00:00Z".parse().expect("instant valide"))
        );
    }

    #[test]
    fn should_refuse_time_when_out_of_range() {
        // Arrange
        let local = DateTime::MAX;

        // Act
        let instant = paris_instant(local);

        // Assert
        assert_eq!(instant, Err(ParisTimeError::OutOfRange));
    }

    #[test]
    fn should_take_first_occurrence_when_repeated_by_winter_change() {
        // Arrange
        let local = date(2027, 10, 31).at(2, 30, 0, 0);

        // Act
        let instant = paris_instant(local);

        // Assert
        assert_eq!(
            instant,
            Ok("2027-10-31T00:30:00Z".parse().expect("instant valide"))
        );
    }

    fn local_hour(instant: &str) -> i8 {
        paris_time(instant.parse().expect("instant valide")).hour()
    }

    #[test]
    fn should_add_one_hour_when_converting_winter_instant() {
        // Arrange
        let instant = "2026-01-15T12:00:00Z";

        // Act
        let hour = local_hour(instant);

        // Assert
        assert_eq!(hour, 13);
    }

    #[test]
    fn should_add_two_hours_when_converting_summer_instant() {
        // Arrange
        let instant = "2026-07-15T12:00:00Z";

        // Act
        let hour = local_hour(instant);

        // Assert
        assert_eq!(hour, 14);
    }
}
