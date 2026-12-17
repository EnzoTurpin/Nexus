//! Requêtes de recherche plein texte (FTS5).
//!
//! Le texte tapé n'est jamais passé brut à `MATCH` : `"`, `NOT`, `*` ou `:` y feraient échouer
//! la requête, ou en changeraient le sens. Chaque mot devient une chaîne entre guillemets ;
//! les mots se combinent par un ET implicite.

/// Requête FTS5 sûre pour le texte saisi ; `None` si le texte ne contient aucun mot.
pub(crate) fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split_whitespace()
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_quote_each_term_when_query_has_words() {
        // Arrange
        let text = "rendez-vous  dentiste";

        // Act
        let query = fts_query(text);

        // Assert
        assert_eq!(query.as_deref(), Some("\"rendez-vous\" \"dentiste\""));
    }

    #[test]
    fn should_double_quotes_when_term_contains_quote() {
        // Arrange
        let text = "dit\"il";

        // Act
        let query = fts_query(text);

        // Assert
        assert_eq!(query.as_deref(), Some("\"dit\"\"il\""));
    }

    #[test]
    fn should_return_none_when_query_is_blank() {
        // Arrange
        let text = "  \t ";

        // Act
        let query = fts_query(text);

        // Assert
        assert_eq!(query, None);
    }

    #[test]
    fn should_neutralize_operators_when_query_has_fts_syntax() {
        // Arrange
        let text = "NOT chat*";

        // Act
        let query = fts_query(text);

        // Assert
        assert_eq!(query.as_deref(), Some("\"NOT\" \"chat*\""));
    }
}
