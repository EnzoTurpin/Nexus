//! Nombres français en toutes lettres.

const SMALL: [&str; 17] = [
    "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze",
    "douze", "treize", "quatorze", "quinze", "seize",
];

const TENS: [&str; 7] = [
    "",
    "dix",
    "vingt",
    "trente",
    "quarante",
    "cinquante",
    "soixante",
];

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

fn small(value: u64) -> &'static str {
    usize::try_from(value)
        .ok()
        .and_then(|index| SMALL.get(index))
        .copied()
        .unwrap_or_default()
}

/// Mois numéro `month`, de 1 à 12.
pub fn month(month: u64) -> Option<&'static str> {
    let index = usize::try_from(month.checked_sub(1)?).ok()?;
    MONTHS.get(index).copied()
}

/// Moins de cent. `last` : rien ne suit, « quatre-vingts » garde alors son « s ».
fn below_hundred(value: u64, last: bool) -> String {
    match value {
        0..=16 => small(value).to_owned(),
        17..=19 => format!("dix-{}", small(value - 10)),
        80 => if last {
            "quatre-vingts"
        } else {
            "quatre-vingt"
        }
        .to_owned(),
        81..=99 => format!("quatre-vingt-{}", below_hundred(value - 80, last)),
        71 => "soixante et onze".to_owned(),
        70..=79 => format!("soixante-{}", below_hundred(value - 60, last)),
        _ => {
            let ten = usize::try_from(value / 10)
                .ok()
                .and_then(|index| TENS.get(index))
                .copied()
                .unwrap_or_default();
            match value % 10 {
                0 => ten.to_owned(),
                1 => format!("{ten} et un"),
                unit => format!("{ten}-{}", small(unit)),
            }
        }
    }
}

fn below_thousand(value: u64, last: bool) -> String {
    let (hundreds, rest) = (value / 100, value % 100);
    let head = match (hundreds, rest) {
        (0, _) => return below_hundred(rest, last),
        (1, _) => "cent".to_owned(),
        (_, 0) if last => format!("{} cents", small(hundreds)),
        _ => format!("{} cent", small(hundreds)),
    };
    if rest == 0 {
        return head;
    }
    format!("{head} {}", below_hundred(rest, last))
}

/// `value` en toutes lettres.
pub fn cardinal(value: u64) -> String {
    if value == 0 {
        return small(0).to_owned();
    }
    let mut words = Vec::new();
    for (size, name) in [(1_000_000_000, "milliard"), (1_000_000, "million")] {
        let count = value / size % 1_000;
        if count > 0 {
            let plural = if count > 1 { "s" } else { "" };
            words.push(format!("{} {name}{plural}", below_thousand(count, true)));
        }
    }
    match value / 1_000 % 1_000 {
        0 => {}
        1 => words.push("mille".to_owned()),
        thousands => words.push(format!("{} mille", below_thousand(thousands, false))),
    }
    if !value.is_multiple_of(1_000) {
        words.push(below_thousand(value % 1_000, true));
    }
    words.join(" ")
}

/// Plus grand nombre que [`cardinal`] sait dire.
pub const MAX: u64 = 999_999_999_999;

/// `value` devant un nom féminin : « vingt et une ».
pub fn feminine(value: u64) -> String {
    let words = cardinal(value);
    if value % 10 == 1 && words.ends_with("un") {
        return format!("{words}e");
    }
    words
}

/// `value` comme rang : « deuxième ».
pub fn ordinal(value: u64) -> String {
    if value == 1 {
        return "premier".to_owned();
    }
    let words = cardinal(value);
    let stem = if let Some(stem) = words.strip_suffix("neuf") {
        format!("{stem}neuv")
    } else if words.ends_with("cinq") {
        format!("{words}u")
    } else if let Some(stem) = words
        .strip_suffix("vingts")
        .map(|stem| format!("{stem}vingt"))
        .or_else(|| {
            words
                .strip_suffix("cents")
                .map(|stem| format!("{stem}cent"))
        })
    {
        stem
    } else {
        words.strip_suffix('e').unwrap_or(&words).to_owned()
    };
    format!("{stem}ième")
}

/// Chiffres lus un par un.
pub fn digits(digits: &str) -> String {
    let words: Vec<&str> = digits
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|digit| small(u64::from(digit)))
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_spell_numbers_when_below_hundred() {
        // Act
        let words = [0, 16, 17, 21, 70, 71, 78, 80, 81, 91, 99].map(cardinal);

        // Assert
        assert_eq!(
            words,
            [
                "zéro",
                "seize",
                "dix-sept",
                "vingt et un",
                "soixante-dix",
                "soixante et onze",
                "soixante-dix-huit",
                "quatre-vingts",
                "quatre-vingt-un",
                "quatre-vingt-onze",
                "quatre-vingt-dix-neuf"
            ]
        );
    }

    #[test]
    fn should_spell_numbers_when_large() {
        // Act
        let words = [100, 200, 342, 1_000, 2_026, 80_000, 1_000_000, MAX].map(cardinal);

        // Assert
        assert_eq!(
            words,
            [
                "cent",
                "deux cents",
                "trois cent quarante-deux",
                "mille",
                "deux mille vingt-six",
                "quatre-vingt mille",
                "un million",
                "neuf cent quatre-vingt-dix-neuf milliards neuf cent quatre-vingt-dix-neuf \
                 millions neuf cent quatre-vingt-dix-neuf mille neuf cent quatre-vingt-dix-neuf"
            ]
        );
    }

    #[test]
    fn should_agree_with_feminine_when_number_ends_with_one() {
        // Act
        let words = [1, 21, 12, 11].map(feminine);

        // Assert
        assert_eq!(words, ["une", "vingt et une", "douze", "onze"]);
    }

    #[test]
    fn should_name_rank_when_ordinal() {
        // Act
        let words = [1, 2, 4, 5, 9, 21, 80, 200].map(ordinal);

        // Assert
        assert_eq!(
            words,
            [
                "premier",
                "deuxième",
                "quatrième",
                "cinquième",
                "neuvième",
                "vingt et unième",
                "quatre-vingtième",
                "deux centième"
            ]
        );
    }

    #[test]
    fn should_name_month_when_number_is_valid() {
        // Act
        let names = [1, 12, 0, 13].map(month);

        // Assert
        assert_eq!(names, [Some("janvier"), Some("décembre"), None, None]);
    }

    #[test]
    fn should_read_each_digit_when_asked() {
        // Act
        let words = digits("007");

        // Assert
        assert_eq!(words, "zéro zéro sept");
    }
}
