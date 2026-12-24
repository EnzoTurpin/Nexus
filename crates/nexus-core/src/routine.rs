//! Horaire d'une routine (ADR-0025) : des jours de la semaine et une heure, à Paris.

use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ToSpan as _};

use crate::paris::{paris_instant, paris_time};

const MINUTES_PER_DAY: u16 = 24 * 60;

/// Jours et heure d'une routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutineSchedule {
    /// Lundi au bit 0, dimanche au bit 6.
    days: u8,
    minute: u16,
}

impl RoutineSchedule {
    /// Horaire des jours `days`, un bit par jour depuis lundi, à la minute `minute` du jour ; rien
    /// sans aucun jour ou hors d'une journée.
    #[must_use]
    pub const fn new(days: u8, minute: u16) -> Option<Self> {
        if days == 0 || days > 0b111_1111 || minute >= MINUTES_PER_DAY {
            return None;
        }
        Some(Self { days, minute })
    }

    /// Jours, un bit chacun depuis lundi.
    #[must_use]
    pub const fn days(self) -> u8 {
        self.days
    }

    /// Minute du jour.
    #[must_use]
    pub const fn minute(self) -> u16 {
        self.minute
    }

    /// Dernière échéance jusqu'à `now`.
    #[must_use]
    pub fn last_until(self, now: Timestamp) -> Option<Timestamp> {
        let today = paris_time(now).date();
        (0..=7)
            .filter_map(|ago| today.checked_sub(ago.days()).ok())
            .filter(|date| self.includes(date.weekday()))
            .filter_map(|date| self.instant_on(date))
            .find(|at| *at <= now)
    }

    fn includes(self, day: Weekday) -> bool {
        let rank = day.to_monday_zero_offset();
        self.days >> rank & 1 == 1
    }

    /// Instant de l'échéance du jour `date`. Une heure sautée au passage à l'heure d'été sonne une
    /// heure plus tard.
    fn instant_on(self, date: Date) -> Option<Timestamp> {
        let hour = i8::try_from(self.minute / 60).ok()?;
        let minute = i8::try_from(self.minute % 60).ok()?;
        let local = date.at(hour, minute, 0, 0);
        paris_instant(local)
            .or_else(|_skipped| paris_instant(local.saturating_add(1.hour())))
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_DAY: u8 = 0b111_1111;
    const EIGHT: u16 = 8 * 60;

    fn at(text: &str) -> Timestamp {
        text.parse().expect("instant valide")
    }

    fn last(days: u8, minute: u16, now: &str) -> Option<Timestamp> {
        RoutineSchedule::new(days, minute)
            .expect("horaire valide")
            .last_until(at(now))
    }

    #[test]
    fn should_be_today_when_time_is_past() {
        // Act
        let last = last(EVERY_DAY, EIGHT, "2026-12-24T07:00:00Z");

        // Assert
        assert_eq!(last, Some(at("2026-12-24T07:00:00Z")));
    }

    #[test]
    fn should_be_yesterday_when_time_is_to_come() {
        // Act
        let last = last(EVERY_DAY, EIGHT, "2026-12-24T06:59:59Z");

        // Assert
        assert_eq!(last, Some(at("2026-12-23T07:00:00Z")));
    }

    #[test]
    fn should_be_last_week_when_only_day_is_today_and_time_to_come() {
        // Arrange : le 24 décembre 2026 est un jeudi.
        let thursday = 1 << 3;

        // Act
        let last = last(thursday, EIGHT, "2026-12-24T06:00:00Z");

        // Assert
        assert_eq!(last, Some(at("2026-12-17T07:00:00Z")));
    }

    #[test]
    fn should_run_an_hour_later_when_time_is_skipped_in_spring() {
        // Arrange : le 28 mars 2027, 2 h 30 n'existe pas à Paris.
        let half_past_two = 2 * 60 + 30;

        // Act
        let last = last(EVERY_DAY, half_past_two, "2027-03-28T10:00:00Z");

        // Assert
        assert_eq!(last, Some(at("2027-03-28T01:30:00Z")));
    }

    #[test]
    fn should_refuse_schedule_when_it_never_happens() {
        // Act
        let schedules = [
            RoutineSchedule::new(0, EIGHT),
            RoutineSchedule::new(128, EIGHT),
            RoutineSchedule::new(1, MINUTES_PER_DAY),
        ];

        // Assert
        assert_eq!(schedules, [None; 3]);
    }
}
