//! Heures, dates, prix, mesures et nombres d'une phrase, écrits comme ils se disent.

use super::numbers::{MAX, cardinal, digits, feminine, month, ordinal};

/// Unité : son signe, son nom et son genre.
struct Unit {
    sign: &'static str,
    one: &'static str,
    many: &'static str,
    feminine: bool,
}

const fn unit(sign: &'static str, one: &'static str, many: &'static str) -> Unit {
    Unit {
        sign,
        one,
        many,
        feminine: false,
    }
}

/// Le signe le plus long d'abord : « km/h » avant « km ».
const UNITS: &[Unit] = &[
    unit("km/h", "kilomètre heure", "kilomètres heure"),
    unit("kWh", "kilowatt-heure", "kilowatts-heure"),
    Unit {
        sign: "min",
        one: "minute",
        many: "minutes",
        feminine: true,
    },
    unit("°C", "degré", "degrés"),
    unit("km", "kilomètre", "kilomètres"),
    unit("cm", "centimètre", "centimètres"),
    unit("mm", "millimètre", "millimètres"),
    unit("m²", "mètre carré", "mètres carrés"),
    unit("kg", "kilo", "kilos"),
    unit("mg", "milligramme", "milligrammes"),
    unit("cl", "centilitre", "centilitres"),
    unit("ml", "millilitre", "millilitres"),
    unit("Ko", "kilo-octet", "kilo-octets"),
    unit("Mo", "méga-octet", "méga-octets"),
    unit("Go", "giga-octet", "giga-octets"),
    unit("To", "téra-octet", "téra-octets"),
    unit("kW", "kilowatt", "kilowatts"),
    unit("$", "dollar", "dollars"),
    unit("%", "pour cent", "pour cent"),
    unit("°", "degré", "degrés"),
    unit("m", "mètre", "mètres"),
    unit("g", "gramme", "grammes"),
    unit("L", "litre", "litres"),
    unit("l", "litre", "litres"),
    unit("W", "watt", "watts"),
    Unit {
        sign: "s",
        one: "seconde",
        many: "secondes",
        feminine: true,
    },
];

/// Écrit en lettres chaque quantité de `text`.
pub fn in_words(text: &str) -> String {
    let mut words = String::with_capacity(text.len() * 2);
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        if next.is_ascii_digit() {
            // « MP3 » : le nombre se détache du mot.
            if words.ends_with(char::is_alphabetic) {
                words.push(' ');
            }
            let (said, left) = quantity(rest);
            words.push_str(&said);
            if left.starts_with(char::is_alphabetic) {
                words.push(' ');
            }
            rest = left;
            continue;
        }
        let left = rest.get(next.len_utf8()..).unwrap_or_default();
        let negative = matches!(next, '-' | '−')
            && left.starts_with(|c: char| c.is_ascii_digit())
            && (words.is_empty() || words.ends_with(|c: char| c.is_whitespace() || c == '('));
        if negative {
            words.push_str("moins ");
        } else {
            words.push(next);
        }
        rest = left;
    }
    words
}

/// Lit la quantité au début de `text` et rend la suite.
fn quantity(text: &str) -> (String, &str) {
    let readings = [date, fraction, clock, version, amount, rank];
    if let Some(found) = readings.iter().find_map(|read| read(text)) {
        return found;
    }
    let (value, left) = grouped(text);
    let said = match value.parse() {
        Ok(number) if number <= MAX && counts_feminine(left) => feminine(number),
        _ => whole(&value),
    };
    // « 10-12 » : un intervalle.
    match left.strip_prefix(['-', '–']) {
        Some(end) if end.starts_with(|c: char| c.is_ascii_digit()) => (format!("{said} à "), end),
        _ => (said, left),
    }
}

/// Noms féminins que NEXUS compte souvent : « vingt et une personnes ».
const FEMININE_NOUNS: &[&str] = &[
    "heure",
    "minute",
    "seconde",
    "journée",
    "semaine",
    "année",
    "fois",
    "personne",
    "page",
    "note",
    "tâche",
    "application",
    "photo",
    "image",
    "ligne",
    "chose",
    "question",
    "réponse",
    "étape",
    "vidéo",
];

/// Vrai si le mot qui suit le nombre est l'un de ces noms, au singulier ou au pluriel.
fn counts_feminine(after: &str) -> bool {
    let after = after.trim_start_matches(is_space);
    let end = after
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(after.len());
    let word = after.get(..end).unwrap_or_default();
    FEMININE_NOUNS
        .iter()
        .any(|noun| word == *noun || word.strip_suffix('s') == Some(noun))
}

/// « 1/2 », « 1/4 » ou « 3/4 ».
fn fraction(text: &str) -> Option<(String, &str)> {
    let (said, left) = [
        ("1/2", "un demi"),
        ("1/4", "un quart"),
        ("3/4", "trois quarts"),
    ]
    .iter()
    .find_map(|(written, said)| Some((*said, text.strip_prefix(written)?)))?;
    let alone = !left.starts_with(|c: char| c.is_ascii_digit() || c == '/');
    alone.then(|| (said.to_owned(), left))
}

/// Chiffres au début de `text`, et la suite.
fn leading_digits(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at(end)
}

const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}')
}

/// Nombre dont les milliers peuvent être séparés par une espace : « 12 500 ».
fn grouped(text: &str) -> (String, &str) {
    let (first, mut left) = leading_digits(text);
    let mut value = first.to_owned();
    if first.len() > 3 || first.starts_with('0') {
        return (value, left);
    }
    while let Some(next) = left.strip_prefix(is_space) {
        let (group, after) = leading_digits(next);
        if group.len() != 3 {
            break;
        }
        value.push_str(group);
        left = after;
    }
    (value, left)
}

/// Nombre entier ; un zéro de tête ou un nombre immense se lit chiffre par chiffre.
fn whole(value: &str) -> String {
    let zeros = value.len() - value.trim_start_matches('0').len();
    if zeros > 0 && value.len() > 1 {
        let (zeros, left) = value.split_at(zeros);
        if left.is_empty() {
            return digits(zeros);
        }
        return format!("{} {}", digits(zeros), whole(left));
    }
    match value.parse::<u64>() {
        Ok(number) if number <= MAX => cardinal(number),
        _ => digits(value),
    }
}

/// « 23/12/2026 » ou « 2026-12-23 ».
fn date(text: &str) -> Option<(String, &str)> {
    let (first, left) = leading_digits(text);
    let (separator, day_first) = match first.len() {
        1 | 2 => ('/', true),
        4 => ('-', false),
        _ => return None,
    };
    let (middle, left) = leading_digits(left.strip_prefix(separator)?);
    let (last, left) = leading_digits(left.strip_prefix(separator)?);
    let (day, year) = if day_first {
        (first, last)
    } else {
        (last, first)
    };
    let day: u64 = day.parse().ok().filter(|day| (1..=31).contains(day))?;
    if year.len() != 4 {
        return None;
    }
    let day = if day == 1 { ordinal(1) } else { cardinal(day) };
    let month = month(middle.parse().ok()?)?;
    Some((format!("{day} {month} {}", whole(year)), left))
}

/// « 10 h 30 », « 10h » ou « 10:30 ».
fn clock(text: &str) -> Option<(String, &str)> {
    let (hours, left) = leading_digits(text);
    let hours: u64 = hours.parse().ok()?;
    let (minutes, left) = if let Some(after) = left.strip_prefix(':') {
        let (minutes, after) = two_digits(after)?;
        if hours > 23 || after.starts_with(':') {
            return None;
        }
        (minutes, after)
    } else {
        let after = left.trim_start_matches(is_space).strip_prefix('h')?;
        // « 10h30 » est une heure, « 3 habitants » n'en est pas une.
        if after.starts_with(|c: char| continues_word(c) && !c.is_ascii_digit()) {
            return None;
        }
        two_digits(after.trim_start_matches(is_space)).unwrap_or((0, after))
    };
    let mut said = format!("{} heure", feminine(hours));
    if hours > 1 {
        said.push('s');
    }
    if minutes > 0 {
        said = format!("{said} {}", feminine(minutes));
    }
    Some((said, left))
}

/// Minutes écrites sur deux chiffres.
fn two_digits(text: &str) -> Option<(u64, &str)> {
    let (minutes, left) = leading_digits(text);
    let value = minutes.parse().ok().filter(|value| *value < 60)?;
    (minutes.len() == 2).then_some((value, left))
}

fn continues_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '’')
}

/// « 1.2.3 » : au moins deux points.
fn version(text: &str) -> Option<(String, &str)> {
    let (first, mut left) = leading_digits(text);
    let mut parts = vec![whole(first)];
    while let Some(after) = left.strip_prefix('.') {
        let (part, after) = leading_digits(after);
        if part.is_empty() {
            break;
        }
        parts.push(whole(part));
        left = after;
    }
    (parts.len() > 2).then(|| (parts.join(" point "), left))
}

/// Nombre à virgule, prix ou mesure.
fn amount(text: &str) -> Option<(String, &str)> {
    let (value, left) = grouped(text);
    let decimals = left
        .strip_prefix([',', '.'])
        .map(leading_digits)
        .filter(|(decimals, _)| !decimals.is_empty());
    let (decimals, left) = decimals.unwrap_or(("", left));
    let after = left.trim_start_matches(is_space);
    if let Some(after) = after.strip_prefix('€') {
        return Some((euros(&value, decimals), after));
    }
    let found = UNITS.iter().find_map(|unit| {
        let after = after.strip_prefix(unit.sign)?;
        (!after.starts_with(continues_word)).then_some((unit, after))
    });
    let number: u64 = value.parse().unwrap_or(u64::MAX);
    if let Some((unit, after)) = found {
        let name = if number < 2 { unit.one } else { unit.many };
        let said = if unit.feminine && decimals.is_empty() && number <= MAX {
            feminine(number)
        } else {
            with_decimals(&value, decimals)
        };
        return Some((format!("{said} {name}"), after));
    }
    (!decimals.is_empty()).then(|| (with_decimals(&value, decimals), left))
}

fn with_decimals(value: &str, decimals: &str) -> String {
    if decimals.is_empty() {
        return whole(value);
    }
    format!("{} virgule {}", whole(value), whole(decimals))
}

/// « seize euros cinquante », « cinquante centimes ».
fn euros(value: &str, decimals: &str) -> String {
    let number: u64 = value.parse().unwrap_or(u64::MAX);
    let cents = match decimals.len() {
        0 => 0,
        1 => decimals.parse::<u64>().unwrap_or_default() * 10,
        2 => decimals.parse().unwrap_or_default(),
        // « 0,125 € » : un tarif, pas une somme.
        _ => return format!("{} euro", with_decimals(value, decimals)),
    };
    let plural = |count: u64| if count > 1 { "s" } else { "" };
    if number == 0 && cents > 0 {
        return format!("{} centime{}", cardinal(cents), plural(cents));
    }
    let name = format!("euro{}", plural(number));
    // « un million d'euros ».
    let link = if number > 0 && number.is_multiple_of(1_000_000) {
        "d'"
    } else {
        ""
    };
    let said = format!("{} {link}{name}", whole(value));
    if cents == 0 {
        return said;
    }
    format!("{said} {}", cardinal(cents))
}

/// « 1er », « 2e », « 3ème ».
fn rank(text: &str) -> Option<(String, &str)> {
    let (value, left) = leading_digits(text);
    let number: u64 = value.parse().ok().filter(|number| *number <= MAX)?;
    let endings = ["ère", "ème", "eme", "nde", "er", "re", "nd", "e"];
    let (ending, left) = endings
        .iter()
        .find_map(|ending| Some((*ending, left.strip_prefix(ending)?)))?;
    if left.starts_with(continues_word) || number == 0 {
        return None;
    }
    let said = match (number, ending) {
        (1, "ère" | "re") => "première".to_owned(),
        _ => ordinal(number),
    };
    Some((said, left))
}

#[cfg(test)]
#[path = "quantities_tests.rs"]
mod tests;
