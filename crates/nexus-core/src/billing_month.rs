//! Mois de facturation : le mois civil à l'heure de Paris (ADR-0012).
//!
//! Le fuseau est intégré à la compilation (feature `static` de jiff) : le calcul ne peut pas
//! échouer et donne le même résultat sous Windows et sous Linux. Ses règles sont celles de la
//! version de jiff ; une mise à jour de jiff suffit à suivre un changement de l'heure légale.

use jiff::Timestamp;
use jiff::tz::{self, TimeZone};

static PARIS: TimeZone = tz::get!("Europe/Paris");

/// Mois civil, à l'heure de Paris, auquel une dépense est rattachée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BillingMonth {
    year: i16,
    month: i8,
}

impl BillingMonth {
    /// Mois de facturation qui contient `instant`.
    #[must_use]
    pub fn containing(instant: Timestamp) -> Self {
        let local = PARIS.to_datetime(instant);
        Self {
            year: local.year(),
            month: local.month(),
        }
    }

    /// Année, par exemple 2026.
    #[must_use]
    pub const fn year(self) -> i16 {
        self.year
    }

    /// Mois, de 1 à 12.
    #[must_use]
    pub const fn month(self) -> i8 {
        self.month
    }

    /// Clé enregistrée en base : `AAAAMM`, par exemple 202612.
    #[must_use]
    pub fn as_key(self) -> i32 {
        i32::from(self.year) * 100 + i32::from(self.month)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, FixedClock};

    fn month_of(text: &str) -> BillingMonth {
        BillingMonth::containing(text.parse().expect("instant de test valide"))
    }

    #[test]
    fn should_return_december_when_utc_late_november_is_december_in_paris() {
        // Arrange
        let instant = "2026-11-30T23:30:00Z";

        // Act
        let month = month_of(instant);

        // Assert
        assert_eq!((month.year(), month.month()), (2026, 12));
    }

    #[test]
    fn should_return_april_when_utc_end_of_march_is_april_in_paris() {
        // Arrange
        let instant = "2027-03-31T22:30:00Z";

        // Act
        let month = month_of(instant);

        // Assert
        assert_eq!((month.year(), month.month()), (2027, 4));
    }

    #[test]
    fn should_stay_in_december_when_one_second_before_paris_midnight() {
        // Arrange
        let instant = "2026-12-31T22:59:59Z";

        // Act
        let month = month_of(instant);

        // Assert
        assert_eq!((month.year(), month.month()), (2026, 12));
    }

    #[test]
    fn should_roll_over_to_next_year_when_paris_new_year() {
        // Arrange
        let instant = "2026-12-31T23:00:00Z";

        // Act
        let month = month_of(instant);

        // Assert
        assert_eq!((month.year(), month.month()), (2027, 1));
    }

    #[test]
    fn should_order_months_chronologically_when_compared() {
        // Arrange
        let december = month_of("2026-12-15T12:00:00Z");
        let january = month_of("2027-01-15T12:00:00Z");

        // Act
        let ordered = december < january;

        // Assert
        assert!(ordered);
    }

    #[test]
    fn should_encode_key_as_yyyymm_when_month_is_december() {
        // Arrange
        let month = month_of("2026-12-15T12:00:00Z");

        // Act
        let key = month.as_key();

        // Assert
        assert_eq!(key, 202_612);
    }

    #[test]
    fn should_pad_month_when_key_is_january() {
        // Arrange
        let month = month_of("2027-01-15T12:00:00Z");

        // Act
        let key = month.as_key();

        // Assert
        assert_eq!(key, 202_701);
    }

    #[test]
    fn should_match_fixed_clock_month_when_reading_injected_clock() {
        // Arrange
        let clock = FixedClock::new(
            "2026-06-30T22:30:00Z"
                .parse()
                .expect("instant de test valide"),
        );

        // Act
        let month = BillingMonth::containing(clock.now());

        // Assert
        assert_eq!((month.year(), month.month()), (2026, 7));
    }
}
