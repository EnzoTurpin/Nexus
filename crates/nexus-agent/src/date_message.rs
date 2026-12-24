//! Message système qui donne la date et l'heure à Paris (ADR-0004).
//!
//! Il suit chaque message de l'utilisateur. Le placer dans le prompt système changerait le début
//! de chaque requête et invaliderait le cache.

use anthropic::types::beta::messages::BetaMessageParam;
use jiff::Timestamp;
use jiff::civil::Weekday;
use nexus_core::paris_time;

const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// Message système de date pour l'instant `now`.
pub(crate) fn date_message(now: Timestamp) -> BetaMessageParam {
    BetaMessageParam::system(date_text(now))
}

pub(crate) fn date_text(now: Timestamp) -> String {
    let local = paris_time(now);
    let month_index = usize::try_from(local.month() - 1).unwrap_or(0);
    let month = MONTHS.get(month_index).copied().unwrap_or("");
    format!(
        "Date et heure à Paris : {} {} {} {}, {} h {:02}.",
        weekday(local.weekday()),
        local.day(),
        month,
        local.year(),
        local.hour(),
        local.minute(),
    )
}

const fn weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "lundi",
        Weekday::Tuesday => "mardi",
        Weekday::Wednesday => "mercredi",
        Weekday::Thursday => "jeudi",
        Weekday::Friday => "vendredi",
        Weekday::Saturday => "samedi",
        Weekday::Sunday => "dimanche",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(instant: &str) -> Timestamp {
        instant.parse().expect("instant valide")
    }

    #[test]
    fn should_state_paris_local_time_when_building_date_message() {
        // Arrange : 13 h 05 UTC en hiver, 14 h 05 à Paris.
        let now = at("2026-12-17T13:05:00Z");

        // Act
        let text = date_text(now);

        // Assert
        assert_eq!(
            text,
            "Date et heure à Paris : jeudi 17 décembre 2026, 14 h 05."
        );
    }

    #[test]
    fn should_use_system_role_when_building_date_message() {
        // Arrange
        let now = at("2026-07-14T08:00:00Z");

        // Act
        let message = date_message(now);

        // Assert
        assert_eq!(message.kind(), "system");
    }
}
