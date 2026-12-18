//! Heure légale de Paris, fuseau de référence de NEXUS (ADR-0012).
//!
//! Le fuseau est intégré à la compilation (feature `static` de jiff) : la conversion ne peut pas
//! échouer et donne le même résultat sous Windows et sous Linux. Ses règles sont celles de la
//! version de jiff ; une mise à jour de jiff suffit à suivre un changement de l'heure légale.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{self, TimeZone};

static PARIS: TimeZone = tz::get!("Europe/Paris");

/// Date et heure locales de Paris à l'instant donné.
#[must_use]
pub fn paris_time(instant: Timestamp) -> DateTime {
    PARIS.to_datetime(instant)
}

#[cfg(test)]
mod tests {
    use super::*;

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
