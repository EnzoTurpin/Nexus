//! Repérage de textes qui se ressemblent, sans modèle ni réseau (ADR-0027).

use std::collections::{BTreeMap, BTreeSet};

/// Au-delà, les textes suivants ne sont pas comparés : le coût croît avec le carré du nombre.
const MAX_COMPARED: usize = 1_000;
/// Part de mots communs, en pourcentage, à partir de laquelle deux textes se ressemblent.
const MIN_SHARED_PERCENT: usize = 60;

/// Numéro du groupe de chaque texte, à partir de 0 ; `None` pour un texte qui ne ressemble à aucun autre.
///
/// Deux textes se ressemblent s'ils partagent au moins 60 % de leurs mots, sans tenir compte des
/// accents, de la casse ni des mots d'une ou deux lettres.
#[must_use]
pub fn similar_groups(texts: &[&str]) -> Vec<Option<usize>> {
    let words: Vec<BTreeSet<String>> = texts.iter().take(MAX_COMPARED).map(|t| words(t)).collect();
    // Chaque texte prend l'étiquette du plus ancien qui lui ressemble ; deux groupes reliés fusionnent.
    let mut labels: Vec<usize> = (0..texts.len()).collect();
    for (right, right_words) in words.iter().enumerate() {
        for (left, left_words) in words.iter().enumerate().take(right) {
            let (kept, replaced) = (labels[left], labels[right]);
            if kept != replaced && are_similar(left_words, right_words) {
                for label in &mut labels {
                    if *label == replaced {
                        *label = kept;
                    }
                }
            }
        }
    }
    numbered(&labels)
}

/// Vrai si `text` reprend au moins 60 % des mots de `older` : il a pu en être tiré.
#[must_use]
pub fn repeats(text: &str, older: &str) -> bool {
    let older = words(older);
    let kept = older.intersection(&words(text)).count();
    kept > 0 && kept * 100 >= older.len() * MIN_SHARED_PERCENT
}

/// Remplace les étiquettes partagées par des numéros qui se suivent, et efface les autres.
fn numbered(labels: &[usize]) -> Vec<Option<usize>> {
    let mut sizes = BTreeMap::new();
    for label in labels {
        *sizes.entry(*label).or_insert(0_usize) += 1;
    }
    let mut numbers = BTreeMap::new();
    labels
        .iter()
        .map(|label| {
            (sizes[label] > 1).then(|| {
                let next = numbers.len();
                *numbers.entry(*label).or_insert(next)
            })
        })
        .collect()
}

fn are_similar(left: &BTreeSet<String>, right: &BTreeSet<String>) -> bool {
    let shared = left.intersection(right).count();
    let total = left.len() + right.len() - shared;
    shared > 0 && shared * 100 >= total * MIN_SHARED_PERCENT
}

/// Mots de `text`, en minuscules et sans accents. Les nombres comptent même courts.
fn words(text: &str) -> BTreeSet<String> {
    let folded: String = text
        .chars()
        .flat_map(char::to_lowercase)
        .map(fold)
        .collect();
    folded
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.chars().count() > 2 || word.chars().any(char::is_numeric))
        .map(str::to_owned)
        .collect()
}

/// Lettre sans son accent, pour les accents du français.
const fn fold(character: char) -> char {
    match character {
        'à' | 'â' | 'ä' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ÿ' => 'y',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_group_texts_when_only_case_and_accents_differ() {
        // Arrange
        let texts = ["Maman aime le thé vert", "maman aime le the vert !"];

        // Act
        let groups = similar_groups(&texts);

        // Assert
        assert_eq!(groups, [Some(0), Some(0)]);
    }

    #[test]
    fn should_group_texts_when_one_word_changed() {
        // Arrange
        let texts = [
            "Le rendez-vous chez le dentiste est mardi",
            "Maman aime le thé",
            "Le rendez-vous chez le dentiste est jeudi",
        ];

        // Act
        let groups = similar_groups(&texts);

        // Assert
        assert_eq!(groups, [Some(0), None, Some(0)]);
    }

    #[test]
    fn should_not_group_texts_when_they_share_few_words() {
        // Arrange
        let texts = [
            "Maman aime le thé vert",
            "Maman aime les promenades en forêt",
        ];

        // Act
        let groups = similar_groups(&texts);

        // Assert
        assert_eq!(groups, [None, None]);
    }

    #[test]
    fn should_not_group_texts_when_they_have_no_word() {
        // Arrange
        let texts = ["!!", "??"];

        // Act
        let groups = similar_groups(&texts);

        // Assert
        assert_eq!(groups, [None, None]);
    }

    #[test]
    fn should_see_repetition_when_text_merges_an_older_one() {
        // Arrange
        let merged = "Maman aime le thé vert, qui coûte 3 € chez le marchand du coin";

        // Act
        let repeated = repeats(merged, "Le thé vert coûte 3 €");

        // Assert
        assert!(repeated);
    }

    #[test]
    fn should_not_see_repetition_when_only_one_word_is_shared() {
        // Arrange
        let text = "Maman aime le thé";

        // Act
        let repeated = repeats(text, "Le thé vert coûte 3 € chez le marchand");

        // Assert
        assert!(!repeated);
    }

    #[test]
    fn should_merge_groups_when_a_later_text_links_them() {
        // Arrange : les deux premiers ne partagent que trois mots sur sept.
        let texts = [
            "chat roux dort salon midi",
            "chat roux dort jardin soir",
            "chat roux dort salon midi jardin soir",
        ];

        // Act
        let groups = similar_groups(&texts);

        // Assert
        assert_eq!(groups, [Some(0), Some(0), Some(0)]);
    }
}
