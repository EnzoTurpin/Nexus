//! Appel de NEXUS par son nom, en tête d'une phrase entendue.

/// « Nexus » tel que Parakeet l'écrit, seul ou collé au mot d'avant (« Dis Nexus », « Hé Nexus »).
/// Liste fermée, relevée sur dix voix, avec et sans bruit : « Lexus » et « annexe » n'y sont pas.
const NAMES: [&str; 10] = [
    "nexus", "nexu", "nextus", "enexus", "anexus", "dinexus", "disnexus", "vinexus", "hénexus",
    "ohnexus",
];

/// « Nexus » dit seul, sans phrase française autour, s'écrit souvent en anglais : « Next us », « Next
/// use », « Next is ». La suite varie trop pour une liste ; c'est la brièveté qui fait l'appel.
const ENGLISH_NAME: &str = "next";

/// Mots qui peuvent précéder le nom sans que la phrase parle d'autre chose.
const GREETINGS: [&str; 13] = [
    "dis", "dit", "di", "du", "hé", "he", "hey", "et", "eh", "ok", "oh", "salut", "bonjour",
];

/// Hésitations : dites seules après « Nexus », elles ne sont pas la demande.
const HESITATIONS: [&str; 12] = [
    "euh", "heu", "eu", "hum", "hmm", "hm", "mmh", "mm", "um", "uh", "ben", "alors",
];

/// Ce que l'écoute a retenu.
#[derive(Clone, PartialEq, Eq)]
pub enum Call {
    /// « Nexus » seul : la demande va suivre.
    Name,
    /// Une demande, sans le nom qui la précède.
    Request(String),
}

/// Le texte entendu n'apparaît jamais.
impl std::fmt::Debug for Call {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Name => "Name",
            Self::Request(_) => "Request(…)",
        })
    }
}

/// Appel contenu dans `text` ; rien si la phrase ne commence pas par le nom de NEXUS. Après un appel
/// (`attentive`), toute phrase est une demande.
pub(crate) fn call_in(text: &str, attentive: bool) -> Option<Call> {
    if is_english_name(text) {
        return Some(Call::Name);
    }
    let request = after_name(text);
    let request = if attentive {
        request.unwrap_or(text)
    } else {
        request?
    };
    if is_hesitation(request) {
        return after_name(text).map(|_| Call::Name);
    }
    let request = request.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    match (request.is_empty(), attentive && after_name(text).is_none()) {
        (false, _) => Some(Call::Request(request.trim_end().to_owned())),
        (true, false) => Some(Call::Name),
        // Un bruit sans mot n'est ni une demande ni un appel.
        (true, true) => None,
    }
}

/// Vrai si `text` ne contient que des hésitations.
fn is_hesitation(text: &str) -> bool {
    let mut words = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .peekable();
    words.peek().is_some() && words.all(|word| HESITATIONS.contains(&word.to_lowercase().as_str()))
}

/// Suite de `text` après le nom, au besoin précédé d'une salutation.
fn after_name(text: &str) -> Option<&str> {
    let (first, rest) = first_word(text)?;
    if NAMES.contains(&first.as_str()) {
        return Some(rest);
    }
    if !GREETINGS.contains(&first.as_str()) {
        return None;
    }
    let (second, rest) = first_word(rest)?;
    NAMES.contains(&second.as_str()).then_some(rest)
}

/// Vrai si toute la phrase est « Next », suivi d'un mot au plus.
fn is_english_name(text: &str) -> bool {
    let mut words = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let first = words.next().map(str::to_lowercase);
    first.as_deref() == Some(ENGLISH_NAME) && words.count() <= 1
}

/// Premier mot de `text`, en minuscules, et ce qui le suit.
fn first_word(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    let end = text
        .find(|letter: char| !letter.is_alphanumeric())
        .unwrap_or(text.len());
    let (word, rest) = text.split_at_checked(end)?;
    (!word.is_empty()).then(|| (word.to_lowercase(), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(text: &str) -> Option<Call> {
        Some(Call::Request(text.to_owned()))
    }

    #[test]
    fn should_keep_only_request_when_name_comes_first() {
        // Arrange
        let heard = [
            "Nexus, quelle heure est-il?",
            "NEXUS quelle heure est-il?",
            "Dis Nexus, quelle heure est-il?",
            "Dinexus quelle heure est-il?",
            "Et Nexus... quelle heure est-il?",
        ];

        // Act
        let calls = heard.map(|text| call_in(text, false));

        // Assert
        assert!(
            calls
                .iter()
                .all(|call| *call == request("quelle heure est-il?"))
        );
    }

    #[test]
    fn should_wait_for_request_when_only_name_is_said() {
        // Act
        let calls = ["Nexus.", "Nexus?", "Hé Nexus !"].map(|text| call_in(text, false));

        // Assert
        assert!(calls.iter().all(|call| *call == Some(Call::Name)));
    }

    #[test]
    fn should_wait_for_request_when_name_alone_is_written_in_english() {
        // Arrange
        let heard = ["Next us.", "Next use.", "Next is", "Next süß!", "Next."];

        // Act
        let calls = heard.map(|text| [false, true].map(|attentive| call_in(text, attentive)));

        // Assert
        assert!(calls.iter().flatten().all(|call| *call == Some(Call::Name)));
    }

    #[test]
    fn should_ignore_sentence_when_it_only_starts_like_the_english_name() {
        // Arrange
        let heard = ["Next week we go to Paris.", "Nextcloud est en panne."];

        // Act
        let calls = heard.map(|text| call_in(text, false));

        // Assert
        assert!(calls.iter().all(Option::is_none));
    }

    #[test]
    fn should_ignore_sentence_when_name_does_not_come_first() {
        // Arrange
        let heard = [
            "J'ai parlé à Nexus hier.",
            "Tu as vu le nouveau Lexus du voisin?",
            "Annexe la feuille au dossier.",
            "Dis donc, Nexus est là?",
            "Bonjour.",
            "...",
            "",
        ];

        // Act
        let calls = heard.map(|text| call_in(text, false));

        // Assert
        assert!(calls.iter().all(Option::is_none));
    }

    #[test]
    fn should_accept_any_sentence_when_attentive() {
        // Act
        let calls = ["Quelle heure est-il?", "Nexus, quelle heure est-il?"]
            .map(|text| call_in(text, true).is_some());

        // Assert
        assert_eq!(calls, [true, true]);
    }

    #[test]
    fn should_drop_name_when_repeated_while_attentive() {
        // Act
        let call = call_in("Nexus, mets un rappel.", true);

        // Assert
        assert_eq!(call, request("mets un rappel."));
    }

    #[test]
    fn should_ignore_noise_when_attentive() {
        // Act
        let call = call_in("...", true);

        // Assert
        assert_eq!(call, None);
    }

    #[test]
    fn should_keep_waiting_when_only_hesitation_is_heard() {
        // Act
        let calls = ["Euh...", "Nexus, euh."].map(|text| call_in(text, true));

        // Assert
        assert_eq!(calls, [None, Some(Call::Name)]);
    }

    #[test]
    fn should_keep_request_when_it_starts_with_hesitation() {
        // Act
        let call = call_in("Euh, quelle heure est-il?", true);

        // Assert
        assert_eq!(call, request("Euh, quelle heure est-il?"));
    }

    #[test]
    fn should_hide_request_when_debugged() {
        // Act
        let shown = format!("{:?}", Call::Request("secret".to_owned()));

        // Assert
        assert_eq!(shown, "Request(…)");
    }
}
