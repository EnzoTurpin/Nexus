//! Du texte d'une réponse à ce que la voix doit dire.

mod numbers;
mod pronunciation;
mod quantities;
mod script;

pub use script::Script;

/// Morceaux de `sentence` à dire l'un après l'autre. Recoupés une fois écrits comme ils se
/// prononcent : une suite de nombres s'allonge beaucoup en lettres.
pub fn spoken_parts(sentence: &str) -> Vec<String> {
    script::parts(as_spoken(sentence))
}

/// `sentence` écrite comme elle se prononce ; le texte affiché, lui, ne change pas.
fn as_spoken(sentence: &str) -> String {
    pronunciation::respelled(&quantities::in_words(sentence))
}
