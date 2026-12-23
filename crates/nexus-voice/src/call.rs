//! Appel de NEXUS par son nom, en tête d'une phrase entendue.

/// « Nexus » tel que Parakeet l'écrit, seul ou collé au mot d'avant (« Dis Nexus », « Hé Nexus »).
/// Liste fermée, relevée sur dix voix, avec et sans bruit : « Lexus » et « annexe » n'y sont pas.
const NAMES: [&str; 10] = [
    "nexus", "nexu", "nextus", "enexus", "anexus", "dinexus", "disnexus", "vinexus", "hénexus",
    "ohnexus",
];

/// Mots qui peuvent précéder le nom sans que la phrase parle d'autre chose.
const GREETINGS: [&str; 13] = [
    "dis", "dit", "di", "du", "hé", "he", "hey", "et", "eh", "ok", "oh", "salut", "bonjour",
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
    let request = after_name(text);
    let request = if attentive {
        request.unwrap_or(text)
    } else {
        request?
    };
    let request = request.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    match (request.is_empty(), attentive && after_name(text).is_none()) {
        (false, _) => Some(Call::Request(request.trim_end().to_owned())),
        (true, false) => Some(Call::Name),
        // Un bruit sans mot n'est ni une demande ni un appel.
        (true, true) => None,
    }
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
    fn should_hide_request_when_debugged() {
        // Act
        let shown = format!("{:?}", Call::Request("secret".to_owned()));

        // Assert
        assert_eq!(shown, "Request(…)");
    }
}
