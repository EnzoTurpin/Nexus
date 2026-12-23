//! Tests des quantités écrites en lettres.

use super::*;

#[test]
fn should_say_hours_when_time_written() {
    // Act
    let said = in_words("De 10 h 30 à 21h, puis 1 h 01, 08:05 et 10 h 00.");

    // Assert
    assert_eq!(
        said,
        "De dix heures trente à vingt et une heures, puis une heure une, huit heures cinq et \
         dix heures."
    );
}

#[test]
fn should_say_hours_when_written_without_spaces() {
    // Act
    let said = in_words("10h30, 1h05, 21h et 3 habitants");

    // Assert
    assert_eq!(
        said,
        "dix heures trente, une heure cinq, vingt et une heures et trois habitants"
    );
}

#[test]
fn should_say_minus_when_number_in_parentheses() {
    // Act
    let said = in_words("froid (-3 °C)");

    // Assert
    assert_eq!(said, "froid (moins trois degrés)");
}

#[test]
fn should_say_date_when_written_with_digits() {
    // Act
    let said = in_words("Le 23/12/2026, le 01/05/2027 ou le 2026-08-11.");

    // Assert
    assert_eq!(
        said,
        "Le vingt-trois décembre deux mille vingt-six, le premier mai deux mille vingt-sept ou \
         le onze août deux mille vingt-six."
    );
}

#[test]
fn should_say_price_when_amount_in_euros() {
    // Act
    let said = in_words("16,50 €, 1 €, 0,50 €, 12,5 €, 1 200 € et 2 000 000 €");

    // Assert
    assert_eq!(
        said,
        "seize euros cinquante, un euro, cinquante centimes, douze euros cinquante, mille deux \
         cents euros et deux millions d'euros"
    );
}

#[test]
fn should_say_unit_when_measure_written() {
    // Act
    let said = in_words("-3 °C, 80 km/h, 1 min, 21 s, 2,5 kg, 145 Mo et 20 %");

    // Assert
    assert_eq!(
        said,
        "moins trois degrés, quatre-vingts kilomètres heure, une minute, vingt et une \
         secondes, deux virgule cinq kilos, cent quarante-cinq méga-octets et vingt pour cent"
    );
}

#[test]
fn should_say_decimals_when_they_start_with_zero() {
    // Act
    let said = in_words("3,05 et 0,125 €");

    // Assert
    assert_eq!(
        said,
        "trois virgule zéro cinq et zéro virgule cent vingt-cinq euro"
    );
}

#[test]
fn should_say_rank_when_ordinal_written() {
    // Act
    let said = in_words("Le 1er mai, la 1ère fois, le 2e et la 3ème.");

    // Assert
    assert_eq!(
        said,
        "Le premier mai, la première fois, le deuxième et la troisième."
    );
}

#[test]
fn should_agree_number_when_noun_is_feminine() {
    // Act
    let said = in_words("21 personnes, 1 note, 31 jours et 1 mois");

    // Assert
    assert_eq!(
        said,
        "vingt et une personnes, une note, trente et un jours et un mois"
    );
}

#[test]
fn should_say_fraction_when_common_one_written() {
    // Act
    let said = in_words("1/2 litre, 3/4 et 1/20");

    // Assert
    assert_eq!(said, "un demi litre, trois quarts et un/vingt");
}

#[test]
fn should_say_pairs_when_phone_number_written() {
    // Act
    let said = in_words("06 12 34");

    // Assert
    assert_eq!(said, "zéro six douze trente-quatre");
}

#[test]
fn should_say_version_range_and_name_when_digits_are_glued() {
    // Act
    let said = in_words("Version 1.2.3, pages 10-12, MP3, 4K et 3 mots");

    // Assert
    assert_eq!(
        said,
        "Version un point deux point trois, pages dix à douze, MP trois, quatre K et trois mots"
    );
}

#[test]
fn should_read_digits_when_number_is_huge() {
    // Act
    let said = in_words("1234567890123");

    // Assert
    assert_eq!(
        said,
        "un deux trois quatre cinq six sept huit neuf zéro un deux trois"
    );
}

#[test]
fn should_keep_impossible_dates_and_times_when_read() {
    // Act
    let said = in_words("45/12/2026 et 30:75");

    // Assert
    assert_eq!(
        said,
        "quarante-cinq/douze/deux mille vingt-six et trente:soixante-quinze"
    );
}
