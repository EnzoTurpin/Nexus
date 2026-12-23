//! Prononciation. Supertonic lit lettre par lettre, sans dictionnaire : quelques mots s'écrivent donc
//! comme ils se disent. Chaque écriture a été mesurée avec deux reconnaisseurs de parole : seules
//! celles qui font mieux que le mot d'origine sont ici.

/// Mots écrits autrement où qu'ils soient.
const WORDS: &[(&str, &str)] = &[
    ("dix-sept", "dissète"),
    ("dix-huit", "dizuit"),
    ("dix-neuf", "dizneuf"),
    ("août", "oute"),
    ("fils", "fisse"),
];

/// Signes que la voix ne sait pas dire.
const SYMBOLS: &[(char, &str)] = &[
    ('&', " et "),
    ('×', " fois "),
    ('=', " égale "),
    ('+', " plus "),
    ('€', " euros "),
    ('%', " pour cent "),
    ('≤', " au plus "),
    ('≥', " au moins "),
    ('≈', " environ "),
    ('/', " "),
];

/// `text` écrit comme il se prononce, sans signe inconnu de la voix.
pub fn respelled(text: &str) -> String {
    let text = without_symbols(text);
    let mut spoken = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(next) = rest.chars().next() {
        if !is_letter(next) {
            spoken.push(next);
            rest = rest.get(next.len_utf8()..).unwrap_or_default();
            continue;
        }
        let end = rest
            .char_indices()
            .find(|(at, c)| !is_letter(*c) && !joins(rest, *at, *c))
            .map_or(rest.len(), |(at, _)| at);
        let (word, after) = rest.split_at(end);
        spoken.push_str(&spelled(word, after));
        rest = after;
    }
    let spoken = spoken.split_whitespace().collect::<Vec<_>>().join(" ");
    // Une parenthèse devient une virgule : « lait (bio). » → « lait, bio. ».
    spoken
        .replace(" ,", ",")
        .replace(",,", ",")
        .replace(", .", ".")
        .replace(",.", ".")
}

const fn is_letter(c: char) -> bool {
    // Latin, avec ses accents ; le reste des alphabets n'est pas dans le modèle français.
    c.is_ascii_alphabetic() || matches!(c, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ɏ')
}

/// Vrai si le trait d'union à `at` relie deux lettres.
fn joins(text: &str, at: usize, c: char) -> bool {
    c == '-'
        && text
            .get(at + 1..)
            .is_some_and(|after| after.starts_with(is_letter))
}

/// Mot tel qu'il se dit devant `after`.
fn spelled(word: &str, after: &str) -> String {
    // « Soixante-dix » s'entendait « cent dix ».
    let word = &word.replace("oixante", "oissante");
    let lower = word.to_lowercase();
    // « quatre-vingt-dix-huit » : seule la fin change.
    for (written, said) in WORDS {
        if let Some(start) = lower.strip_suffix(written)
            && (start.is_empty() || start.ends_with('-'))
        {
            return format!("{}{said}", word.get(..start.len()).unwrap_or_default());
        }
    }
    for (written, last, before_word) in [("dix", "diss", "dis"), ("six", "siss", "six")] {
        if let Some(start) = lower.strip_suffix(written)
            && (start.is_empty() || start.ends_with('-'))
        {
            // Devant un autre mot, la dernière lettre se tait ou se lie : « dis heures ».
            let followed = after.trim_start().starts_with(is_letter);
            let said = if followed { before_word } else { last };
            return format!("{}{said}", word.get(..start.len()).unwrap_or_default());
        }
    }
    word.to_owned()
}

/// Remplace les signes qui se disent et retire ceux que le modèle ne connaît pas, comme les émojis.
fn without_symbols(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    for c in text.chars() {
        if let Some((_, said)) = SYMBOLS.iter().find(|(symbol, _)| *symbol == c) {
            kept.push_str(said);
        } else if is_letter(c) || matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '-' | '\'') {
            kept.push(c);
        } else {
            match c {
                '’' => kept.push('\''),
                '…' => kept.push_str("..."),
                '–' | '—' | '(' | ')' => kept.push_str(", "),
                _ => kept.push(' '),
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::as_spoken;

    #[test]
    fn should_write_dix_as_heard_when_followed_or_last() {
        // Act
        let spoken = as_spoken("Dix minutes, à 10 h : j'en ai dix.");

        // Assert
        assert_eq!(spoken, "dis minutes, à dis heures : j'en ai diss.");
    }

    #[test]
    fn should_write_compounds_as_heard_when_they_end_with_dix() {
        // Act
        let spoken = as_spoken("17, 18, 19, 70, 90 et 98 ans");

        // Assert
        assert_eq!(
            spoken,
            "dissète, dizuit, dizneuf, soissante-diss, quatre-vingt-dis et quatre-vingt-dizuit ans"
        );
    }

    #[test]
    fn should_leave_other_words_when_they_only_contain_dix() {
        // Act
        let spoken = respelled("Le dixième taxi, un prix fixe : saint-Félix.");

        // Assert
        assert_eq!(spoken, "Le dixième taxi, un prix fixe : saint-Félix.");
    }

    #[test]
    fn should_say_or_drop_symbols_when_text_has_some() {
        // Act
        let spoken = respelled("Lait & œufs 👍 (bio) = l’idée… 日本\0");

        // Assert
        assert_eq!(spoken, "Lait et œufs, bio, égale l'idée...");
    }
}
