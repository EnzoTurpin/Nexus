//! Mots qui font d'un bouton une action à confirmer, en français et en anglais.

use crate::confirmation::is_hidden_character;
use crate::tools::text::folded;

/// Débuts de mots, sans accents ni majuscules. Un mot de trop coûte un accord, un mot oublié une action.
const SENSITIVE_STARTS: &str = "
    envo renvo send sent resen publi republi post repost tweet retweet repond reply transf transm forward
    partag share invit appel call submit soumet soumis diffus stream comment
    supprim suppr delet effac eras remov retir enlev empty clear corbeille poubelle trash discard ignor
    abandon rempla replac overwrit ecras reinit reset archiv desarchiv unarchiv restor restaur jete detrui
    destroy purg fusion merg
    pay paie achet achat buy purchas command order checkout caisse panier cart donat virement enche abonn
    desabonn reabonn subscri unsubscri souscri inscri desinscri register resili regle reserv book louer rent
    vend sell
    accept accord agree autoris authori allow permet permit confirm valid approuv approv approb sign consent
    continu proceed appli apply termin finish finalis refus reject declin deny revoq revok
    connect connex deconn disconn reconn compte account password passe install uninstall desinstall reinstall
    execut lancer launch telecharg download upload televers import export enregistr save sauv activ desactiv
    reactiv enabl disabl bloqu debloqu block unblock quit ferm clos exit leav redemarr restart eteind shutdown
    arret stop annul cancel ouvr open coll paste coup copi copy";

/// Mots entiers, trop courts pour être des débuts : « vide » commencerait « vidéos ».
const SENSITIVE_WORDS: &str = "
    bid bin cut don donner format formater formatter go log login logoff logon logout ok oui run vide vider
    vire yes";

/// Mots d'un bouton au plus ; au-delà, c'est un texte.
const MAX_BUTTON_WORDS: usize = 6;

/// Mots d'un bouton qui touche au presse-papiers : il est à l'utilisateur.
const CLIPBOARD: &str = "coller collez collage paste copier copiez copy couper coupez cut";

/// Mots d'un bouton qui paie.
const PAYMENT: &str = "
    achat acheter achetez buy checkout commander commandez enchere encherir pay payer payez paiement payment
    paypal purchase souscrire virement";

/// Mots qui, à côté de « commande » ou « order », la passent : « Mes commandes » et « Order by date » n'achètent
/// rien.
const ORDERING: &str = "
    complete confirm confirmer confirmez finaliser finalisez finish now passer passez place submit terminer
    terminez valider validez";

/// Premiers mots qui comptent dans un nom trop long pour un bouton.
const FIRST_WORDS: usize = 4;

/// Marques d'une adresse ou d'un chemin, qui mènent un texte hors du champ où il est écrit.
const PLACES: [&str; 6] = ["\\", "//", ":/", "../", "shell:", "www."];

/// Codes et noms de monnaies : un bouton qui affiche un prix achète souvent.
const CURRENCIES: &str = "cad chf dollar dollars eur euro euros gbp usd";

/// Extensions de fichiers qui s'exécutent. « com » n'y est pas : c'est surtout la fin d'une adresse.
const PROGRAMS: &str = "
    appinstaller appx bat cmd cpl exe hta iso jar js jse lnk msi msix msp ps1 reg scr vbe vbs wsf";

/// Longueur au-delà de laquelle un nom n'est plus celui d'un bouton.
const MAX_NAME_CHARS: usize = 200;

/// Vrai si `names` sont lisibles et n'évoquent aucune action à confirmer. Un nom vide, fait de signes, caché
/// ou écrit dans un autre alphabet ne se juge pas.
pub(super) fn names_harmless_action(names: &[String]) -> bool {
    // Le dernier nom est celui du bouton : sans lui, le texte qu'il contient ne dit pas ce qu'il fait.
    names
        .last()
        .is_some_and(|name| words(name).next().is_some())
        && names.iter().all(|name| {
            is_readable(name)
                && !name.chars().any(is_currency)
                && !words(name).any(|word| is_sensitive(&word))
        })
}

/// Vrai si l'un des `names` est celui d'un fichier qui s'exécute.
pub(super) fn names_program(names: &[String]) -> bool {
    names.iter().any(|name| {
        folded(name)
            .split(|character: char| !character.is_alphanumeric() && character != '.')
            .filter_map(|word| word.trim_end_matches('.').rsplit_once('.'))
            .any(|(_, extension)| holds(PROGRAMS, extension))
    })
}

/// Vrai si l'un des `names`, assez court pour un bouton, parle de coller, copier ou couper.
pub(super) fn names_clipboard(names: &[String]) -> bool {
    names.iter().any(|name| {
        let words: Vec<String> = words(name).take(MAX_BUTTON_WORDS + 1).collect();
        // Un nom long ne compte que par son premier mot : « Coller en conservant la mise en forme source ».
        let judged = if words.len() > MAX_BUTTON_WORDS {
            1
        } else {
            words.len()
        };
        words.iter().take(judged).any(|word| holds(CLIPBOARD, word))
    })
}

/// Vrai si l'un des `names` est celui d'un bouton qui paie ou commande.
pub(super) fn names_payment(names: &[String]) -> bool {
    names.iter().any(|name| {
        let mut words: Vec<String> = words(name).collect();
        let has_price =
            name.chars().any(is_currency) || words.iter().any(|word| holds(CURRENCIES, word));
        if words.len() > MAX_BUTTON_WORDS && !has_price {
            words.truncate(FIRST_WORDS);
        }
        let has = |list: &str| words.iter().any(|word| holds(list, word));
        has(PAYMENT) || (has("commande order") && has(ORDERING))
    })
}

/// Vrai si `text` contient une adresse, un chemin ou une variable de Windows.
pub(super) fn holds_place(text: &str) -> bool {
    let text = folded(text);
    PLACES.iter().any(|mark| text.contains(mark)) || text.matches('%').count() > 1
}

fn words(name: &str) -> impl Iterator<Item = String> {
    folded(name)
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}

fn is_sensitive(word: &str) -> bool {
    holds(SENSITIVE_WORDS, word)
        || holds(CURRENCIES, word)
        || SENSITIVE_STARTS
            .split_whitespace()
            .any(|start| word.starts_with(start))
}

fn holds(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|listed| listed == word)
}

const fn is_currency(character: char) -> bool {
    matches!(character, '$' | '£' | '¥' | '\u{20A0}'..='\u{20CF}')
}

/// Un nom vide est lisible : celui du bouton qui contient l'élément peut suffire.
fn is_readable(name: &str) -> bool {
    name.chars().count() <= MAX_NAME_CHARS
        && !name.chars().any(|character| {
            is_hidden_character(character) || (character.is_alphabetic() && !is_latin(character))
        })
}

/// Lettre de l'alphabet latin, accents compris.
const fn is_latin(character: char) -> bool {
    matches!(character, 'a'..='z' | 'A'..='Z' | 'ª' | 'º' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harmless(names: &[&str]) -> bool {
        names_harmless_action(
            &names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn should_let_through_when_names_only_navigate() {
        // Arrange
        let names = [
            "Suivant",
            "Recherche",
            "Fichier",
            "7",
            "Accueil (3)",
            "Vidéos",
            "Données",
            "Logiciels",
            "Next page",
        ];

        // Act
        let stopped: Vec<_> = names
            .into_iter()
            .filter(|name| !harmless(&[name]))
            .collect();

        // Assert
        assert!(stopped.is_empty(), "{stopped:?}");
    }

    #[test]
    fn should_stop_when_name_commits_to_something() {
        // Arrange
        let names = [
            "Envoyer",
            "ENVOYER",
            "Répondre à tous",
            "Supprimer définitivement",
            "Vider la corbeille",
            "Payer 12,50 €",
            "Passer la commande",
            "S’abonner",
            "J'accepte",
            "Place your order",
            "Sign in",
            "OK",
            "Oui",
            "Désinstaller",
            "Se déconnecter",
            "Télécharger",
            "Log out",
        ];

        // Act
        let missed: Vec<_> = names.into_iter().filter(|name| harmless(&[name])).collect();

        // Assert
        assert!(missed.is_empty(), "{missed:?}");
    }

    #[test]
    fn should_stop_when_name_is_a_variant_or_a_price() {
        // Arrange
        let names = [
            "Renvoyer",
            "Resend",
            "Retweet",
            "Se désabonner",
            "Unsubscribe",
            "Débloquer",
            "Mettre à la poubelle",
            "Move to Bin",
            "Jeter",
            "Détruire",
            "Purger",
            "Transmettre",
            "Souscrire",
            "S'inscrire",
            "Register",
            "Résilier",
            "Régler",
            "D'accord",
            "Refuser",
            "Reject",
            "Fusionner",
            "Merge",
            "Révoquer",
            "Ouvrir",
            "Open",
            "Coller",
            "Paste",
            "Couper",
            "Copier",
            "49,99 €",
            "12 EUR",
        ];

        // Act
        let missed: Vec<_> = names.into_iter().filter(|name| harmless(&[name])).collect();

        // Assert
        assert!(missed.is_empty(), "{missed:?}");
    }

    #[test]
    fn should_stop_when_name_cannot_be_judged() {
        // Arrange : vide, signe seul, autre alphabet, lettre cyrillique dans un mot latin, lettre cachée.
        let names = ["", "➤", "Отправить", "Suivаnt", "Sui\u{200B}vant"];

        // Act
        let missed: Vec<_> = names.into_iter().filter(|name| harmless(&[name])).collect();

        // Assert
        assert!(missed.is_empty(), "{missed:?}");
    }

    #[test]
    fn should_let_through_when_only_the_button_is_named() {
        assert!(harmless(&["", "Suivant"]));
    }

    #[test]
    fn should_stop_when_only_the_content_is_named() {
        assert!(!harmless(&["3", ""]));
    }

    #[test]
    fn should_recognise_program_when_name_ends_like_one() {
        // Arrange
        let names = [
            "setup.exe",
            "Facture.PDF.SCR",
            "Ouvrir script.ps1.",
            "exemple.com",
            "photo.jpg",
        ];

        // Act
        let programs = names.map(|name| names_program(&[name.to_owned()]));

        // Assert
        assert_eq!(programs, [true, true, true, false, false]);
    }

    #[test]
    fn should_recognise_clipboard_when_button_starts_with_it() {
        // Arrange
        let names = [
            "Coller\tCtrl+V",
            "Cut",
            "Tout copier",
            "Collection",
            "Coupe du monde",
        ];

        // Act
        let found = names.map(|name| names_clipboard(&[name.to_owned()]));

        // Assert
        assert_eq!(found, [true, true, true, false, false]);
    }

    #[test]
    fn should_recognise_clipboard_when_long_name_starts_with_it() {
        // Arrange
        let names = [
            "Coller en conservant la mise en forme source",
            "Un long texte qui parle de copier une image",
        ];

        // Act
        let found = names.map(|name| names_clipboard(&[name.to_owned()]));

        // Assert
        assert_eq!(found, [true, false]);
    }

    #[test]
    fn should_recognise_payment_when_button_buys() {
        // Arrange
        let names = [
            "Passer la commande",
            "Valider ma commande",
            "Finaliser l'achat",
            "Achat immédiat",
            "Order now",
            "Submit order",
            "Payer maintenant 12,00 € avec ma carte enregistrée",
            "Passer la commande avec obligation de paiement",
            "Je confirme mon panier et je veux payer 45,90 €",
            "Mes commandes",
            "Order by date",
            "Pays de livraison",
            "Le guide complet pour payer moins cher en vacances",
        ];

        // Act
        let found: Vec<_> = names
            .into_iter()
            .filter(|name| names_payment(&[(*name).to_owned()]))
            .collect();

        // Assert
        assert_eq!(found, names[..9]);
    }

    #[test]
    fn should_recognise_place_when_text_is_a_path_or_an_address() {
        // Arrange
        let texts = [
            r"C:\Users",
            "//serveur/partage",
            "c:/temp",
            "%appdata%",
            "shell:startup",
            "https://exemple.com",
            "24/12 à 50 %",
            "Bonjour...",
        ];

        // Act
        let found = texts.map(holds_place);

        // Assert
        assert_eq!(found, [true, true, true, true, true, true, false, false]);
    }

    #[test]
    fn should_stop_when_name_is_too_long_for_a_button() {
        assert!(!harmless(&[&"mot ".repeat(60)]));
    }
}
