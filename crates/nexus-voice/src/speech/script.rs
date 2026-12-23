//! Découpe une réponse en phrases à dire, au fil de son arrivée. Le code, les tableaux et les
//! adresses restent à l'écran : ils ne sont pas lus.

/// Au-delà, une phrase est coupée à une virgule : la première partie se dit sans attendre la fin.
const MAX_CHARS: usize = 240;

/// Points qui ne finissent pas une phrase.
const ABBREVIATIONS: &[&str] = &[
    "M", "MM", "Mme", "Mmes", "Mlle", "Dr", "Pr", "St", "Ste", "cf", "ex", "env", "art", "av", "p",
    "n",
];

/// Réponse en cours d'arrivée.
#[derive(Default)]
pub struct Script {
    line: String,
    /// Clôture du bloc de code en cours : son signe et sa longueur.
    code: Option<(char, usize)>,
}

impl Script {
    /// Ajoute `delta` et rend les phrases devenues complètes.
    pub fn push(&mut self, delta: &str) -> Vec<String> {
        self.line.push_str(delta);
        let mut sentences = Vec::new();
        while let Some(end) = self.line.find('\n') {
            let line: String = self.line.drain(..=end).collect();
            self.whole_line(&line, &mut sentences);
        }
        // Une ligne de code ou de tableau ne se reconnaît qu'entière.
        if self.code.is_none() && !may_be_block(self.line.trim_start()) {
            cut_sentences(&mut self.line, &mut sentences);
        }
        sentences
    }

    /// Fin de la réponse : rend ce qu'il en reste.
    pub fn finish(&mut self) -> Vec<String> {
        let mut sentences = Vec::new();
        let line = std::mem::take(&mut self.line);
        self.whole_line(&line, &mut sentences);
        self.code = None;
        sentences
    }

    fn whole_line(&mut self, line: &str, sentences: &mut Vec<String>) {
        let trimmed = line.trim();
        if let Some((opening, length)) = self.code {
            if fence(trimmed).is_some_and(|(sign, found, after)| {
                sign == opening && found >= length && after.is_empty()
            }) {
                self.code = None;
            }
            return;
        }
        // Une clôture refermée sur la même ligne n'ouvre rien.
        if let Some((sign, length, after)) = fence(trimmed)
            && !after.contains('`')
        {
            self.code = Some((sign, length));
            return;
        }
        if trimmed.starts_with('|') {
            return;
        }
        let mut rest = trimmed.to_owned();
        cut_sentences(&mut rest, sentences);
        add(&rest, sentences);
    }
}

/// Clôture de code au début de `line` : son signe, sa longueur, et la suite.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let sign = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let after = line.trim_start_matches(sign);
    let length = line.len() - after.len();
    (length >= 3).then_some((sign, length, after))
}

/// Vrai si `line`, encore incomplète, est ou peut devenir une clôture de code ou un tableau.
fn may_be_block(line: &str) -> bool {
    let only = |sign: char| !line.is_empty() && line.chars().all(|c| c == sign);
    line.starts_with('|') || fence(line).is_some() || only('`') || only('~')
}

/// Retire de `text` les phrases complètes et les ajoute à `sentences`.
fn cut_sentences(text: &mut String, sentences: &mut Vec<String>) {
    while let Some(end) = sentence_end(text) {
        let sentence: String = text.drain(..end).collect();
        add(&sentence, sentences);
    }
}

/// Fin de la première phrase, seulement si la suite montre qu'une autre commence.
fn sentence_end(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().peekable();
    while let Some((start, mark)) = chars.next() {
        if !matches!(mark, '.' | '!' | '?' | '…') {
            continue;
        }
        let mut end = start + mark.len_utf8();
        while let Some(&(at, next)) = chars.peek() {
            if !matches!(
                next,
                '.' | '!' | '?' | '…' | '»' | '"' | '”' | ')' | '*' | '_'
            ) {
                break;
            }
            end = at + next.len_utf8();
            chars.next();
        }
        let after = text.get(end..).unwrap_or_default();
        let following = after.trim_start();
        let spaced = following.len() < after.len();
        let new_sentence = following
            .chars()
            .next()
            .is_some_and(|next| !next.is_lowercase() && next != '»');
        if spaced && new_sentence && !(mark == '.' && is_inside(text.get(..start))) {
            return Some(end);
        }
    }
    None
}

/// Vrai si le point qui suit `before` appartient à une abréviation, une initiale ou un numéro de
/// liste.
fn is_inside(before: Option<&str>) -> bool {
    let before = before.unwrap_or_default();
    let word = before
        .rsplit(|c: char| c.is_whitespace() || matches!(c, '(' | '*' | '«' | '\''))
        .next()
        .unwrap_or_default();
    let numbered = word.chars().all(|c| c.is_ascii_digit()) && before.trim() == word;
    let initial = word.chars().count() == 1 && word.chars().all(char::is_uppercase);
    numbered || initial || ABBREVIATIONS.contains(&word)
}

/// Ajoute `raw` nettoyé, coupé s'il est long ; rien s'il ne contient aucun mot.
fn add(raw: &str, sentences: &mut Vec<String>) {
    let mut text = readable(raw);
    if !text.chars().any(char::is_alphanumeric) {
        return;
    }
    if !text.ends_with(['.', '!', '?', '…', ':', ';', ',', '»']) {
        text.push('.');
    }
    sentences.extend(parts(text));
}

/// Coupe `text` en morceaux de [`MAX_CHARS`] caractères au plus.
pub fn parts(mut text: String) -> Vec<String> {
    let mut parts = Vec::new();
    while let Some(end) = long_cut(&text) {
        let part: String = text.drain(..end).collect();
        parts.push(part.trim().to_owned());
    }
    let last = text.trim();
    if !last.is_empty() {
        parts.push(last.to_owned());
    }
    parts
}

/// Où couper une phrase trop longue : à la dernière virgule, sinon au dernier espace.
fn long_cut(text: &str) -> Option<usize> {
    let (limit, _) = text.char_indices().nth(MAX_CHARS)?;
    let head = text.get(..limit)?;
    let cut = head.rfind([',', ';', ':']).filter(|at| *at > 0);
    let cut = cut.or_else(|| head.rfind(' ').filter(|at| *at > 0));
    Some(cut.map_or(limit, |at| at + 1))
}

/// Texte de `raw` sans mise en forme ni adresse.
fn readable(raw: &str) -> String {
    let mut rest = without_marker(raw.trim());
    let mut text = String::with_capacity(rest.len());
    let mut previous = ' ';
    while let Some(next) = rest.chars().next() {
        let skipped = skipped(rest);
        if skipped > 0 {
            text.push(' ');
            rest = rest.get(skipped..).unwrap_or_default();
            previous = ' ';
            continue;
        }
        if let Some(said) = comparison(previous, rest) {
            text.push_str(said);
            rest = rest.get(next.len_utf8()..).unwrap_or_default();
            previous = next;
            continue;
        }
        match next {
            '*' | '`' | '~' | '#' | '\\' | '[' | ']' => {}
            '_' | '|' | '<' | '>' => text.push(' '),
            kept => text.push(kept),
        }
        previous = next;
        rest = rest.get(next.len_utf8()..).unwrap_or_default();
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ce que dit le signe au début de `rest` devant un nombre : « < 0 », « > 100 » ou « ~50 ».
fn comparison(previous: char, rest: &str) -> Option<&'static str> {
    let said = match rest.chars().next()? {
        '<' => " moins de ",
        // « -> 3 » est une flèche.
        '>' if !matches!(previous, '-' | '=') => " plus de ",
        '~' if previous != '~' => " environ ",
        _ => return None,
    };
    let after = rest.get(1..)?.trim_start();
    let number = after.trim_start_matches(['-', '−']);
    number
        .starts_with(|c: char| c.is_ascii_digit())
        .then_some(said)
}

/// Ligne sans son signe de titre, de citation ou de liste.
fn without_marker(line: &str) -> &str {
    let line = line.trim_start_matches(['#', '>']).trim_start();
    if let Some(item) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|bullet| line.strip_prefix(bullet))
    {
        return item;
    }
    let item = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if item.len() == line.len() {
        return line;
    }
    [". ", ") "]
        .iter()
        .find_map(|mark| item.strip_prefix(mark))
        .unwrap_or(line)
}

/// Octets à sauter au début de `rest` : une image, la cible d'un lien ou une adresse ; zéro sinon.
fn skipped(rest: &str) -> usize {
    if rest.starts_with("![") || rest.starts_with("](") {
        return rest.find(')').map_or(0, |end| end + 1);
    }
    let is_address = ["http://", "https://", "www."]
        .iter()
        .any(|start| rest.starts_with(start));
    if !is_address {
        return 0;
    }
    rest.find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | ']'))
        .unwrap_or(rest.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phrases rendues quand la réponse arrive caractère par caractère.
    fn sentences(text: &str) -> Vec<String> {
        let mut script = Script::default();
        let mut found: Vec<String> = text
            .chars()
            .flat_map(|c| script.push(c.encode_utf8(&mut [0; 4])))
            .collect();
        found.extend(script.finish());
        found
    }

    #[test]
    fn should_give_first_sentence_when_second_begins() {
        // Arrange
        let mut script = Script::default();

        // Act
        let given = script.push("Bonjour Melvyn. Il");

        // Assert
        assert_eq!(given, ["Bonjour Melvyn."]);
    }

    #[test]
    fn should_give_last_words_when_answer_ends() {
        // Act
        let given = sentences("Oui ! C'est noté");

        // Assert
        assert_eq!(given, ["Oui !", "C'est noté."]);
    }

    #[test]
    fn should_not_cut_when_dot_belongs_to_abbreviation_or_number() {
        // Act
        let given = sentences("M. Martin et J. Durand paient 12.50 euros, etc. sans attendre.");

        // Assert
        assert_eq!(
            given,
            ["M. Martin et J. Durand paient 12.50 euros, etc. sans attendre."]
        );
    }

    #[test]
    fn should_skip_code_and_tables_when_answer_has_some() {
        // Act
        let given = sentences("Voici :\n```rust\nlet a = 1. B\n```\n| a | b |\n|---|---|\nFini.");

        // Assert
        assert_eq!(given, ["Voici :", "Fini."]);
    }

    #[test]
    fn should_keep_only_words_when_text_is_formatted() {
        // Act
        let given = sentences("## Mes *idées*\n- **Lait** et `pain`\n2. Œufs_frais\n---\n> Cité");

        // Assert
        assert_eq!(
            given,
            ["Mes idées.", "Lait et pain.", "Œufs frais.", "Cité."]
        );
    }

    #[test]
    fn should_say_link_name_only_when_answer_has_addresses() {
        // Act
        let given =
            sentences("Lis [la page](https://exemple.fr/a.b) ou https://exemple.fr. ![vue](x.png)");

        // Assert
        assert_eq!(given, ["Lis la page ou."]);
    }

    #[test]
    fn should_cut_at_comma_when_sentence_is_long() {
        // Arrange
        let half = "mot ".repeat(40);
        let long = format!("{}, {}.", half.trim(), half.trim());

        // Act
        let given = sentences(&long);

        // Assert
        assert_eq!(
            given,
            [format!("{},", half.trim()), format!("{}.", half.trim())]
        );
    }

    #[test]
    fn should_cut_anywhere_when_long_text_has_no_space() {
        // Act
        let given = sentences(&"a".repeat(MAX_CHARS + 10));

        // Assert
        assert_eq!(
            given,
            ["a".repeat(MAX_CHARS), format!("{}.", "a".repeat(10))]
        );
    }

    #[test]
    fn should_say_nothing_when_answer_has_no_word() {
        // Act
        let given = sentences("---\n***\n👍");

        // Assert
        assert!(given.is_empty());
    }

    #[test]
    fn should_keep_reading_when_code_closed_on_same_line() {
        // Act
        let said = sentences("```npm install```\nVoilà.");

        // Assert
        assert_eq!(said, ["npm install.", "Voilà."]);
    }

    #[test]
    fn should_skip_whole_block_when_it_contains_shorter_fences() {
        // Act
        let said = sentences("````markdown\n```\ncode\n```\ntexte\n````\nVoilà.");

        // Assert
        assert_eq!(said, ["Voilà."]);
    }

    #[test]
    fn should_say_comparisons_when_before_a_number() {
        // Act
        let said = sentences("S'il fait < 0 °C, > 100 € ou ~50 km ; a -> 3, <b>, ~~40~~.");

        // Assert
        assert_eq!(
            said,
            ["S'il fait moins de 0 °C, plus de 100 € ou environ 50 km ; a - 3, b , 40."]
        );
    }

    #[test]
    fn should_not_wait_for_line_end_when_it_starts_with_inline_code() {
        // Arrange
        let mut script = Script::default();

        // Act
        let said = script.push("`pain` est noté. Autre");

        // Assert
        assert_eq!(said, ["pain est noté."]);
    }
}
