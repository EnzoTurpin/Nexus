//! Règles propres au navigateur (ADR-0023, D7), avant les règles communes. Une page peut mentir sur ses noms, et
//! le navigateur a des raccourcis partout : ce qui n'est pas prévu ici est refusé.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

use super::pilot::{MouseButton, WindowAct};
use super::rules::{BrowserPart, ControlKey, KeyPress, Permission, Target, TargetKind};
use super::sites::{holds_refused, is_new_tab, is_refused, site_name};
use super::steps::permission;
use super::words::{names_harmless_action, names_payment, names_program};

/// Sites d'une tâche.
pub(super) struct Sites<'a> {
    /// Acceptés par l'utilisateur pour cette tâche.
    pub(super) known: &'a BTreeSet<String>,
    /// Refusés par le profil, en plus de ceux que NEXUS refuse toujours.
    pub(super) added: &'a [String],
}

/// Ce que le navigateur interdit, permet ou fait demander ; rien si les règles communes décident.
pub(super) fn for_browser(
    act: &WindowAct,
    target: &Target,
    sites: &Sites<'_>,
) -> Option<Permission> {
    match target.part.as_ref()? {
        BrowserPart::Page(pages) if holds_refused(pages, sites.added) => Some(Permission::Refused),
        // Le champ de recherche d'un nouvel onglet mène où mène la barre d'adresse.
        BrowserPart::Page(_) if leads_to_address(target) => {
            for_address_bar(act, target, sites).or_else(|| for_page(act, target, sites))
        }
        BrowserPart::Page(_) => for_page(act, target, sites).or_else(|| {
            let is_leaving = matches!(act, WindowAct::Scroll { .. })
                || matches!(act, WindowAct::Press(press)
                    if matches!(press.key, ControlKey::Escape | ControlKey::Tab));
            // Un accord de plus, jamais à la place d'un refus.
            (is_foreign(target, sites) && !is_leaving).then(|| match permission(act, target) {
                Permission::Refused => Permission::Refused,
                Permission::Granted | Permission::Ask => Permission::Ask,
            })
        }),
        BrowserPart::AddressBar => for_address_bar(act, target, sites),
        BrowserPart::Navigation => match act {
            WindowAct::Click {
                button: MouseButton::Left,
                times: 1,
                ..
            } => Some(Permission::Granted),
            _ => for_surroundings(act),
        },
        BrowserPart::Other => for_surroundings(act),
    }
}

/// Vrai si `target` écrit une adresse : la barre d'adresse, ou un nouvel onglet, dont le champ de recherche mène
/// au même endroit.
pub(super) fn leads_to_address(target: &Target) -> bool {
    match &target.part {
        Some(BrowserPart::AddressBar) => true,
        Some(BrowserPart::Page(pages)) => pages.last().is_some_and(|page| is_new_tab(page)),
        _ => false,
    }
}

/// Vrai si `target` est dans un cadre d'un autre site que ceux acceptés.
fn is_foreign(target: &Target, sites: &Sites<'_>) -> bool {
    let Some(BrowserPart::Page(pages)) = &target.part else {
        return false;
    };
    pages
        .iter()
        .filter_map(|page| site_name(page))
        .any(|site| !sites.known.contains(&site))
}

fn for_page(act: &WindowAct, target: &Target, sites: &Sites<'_>) -> Option<Permission> {
    let is_text = matches!(target.kind, TargetKind::Text { .. });
    let pays = !is_text && names_payment(&target.names);
    let is_refused = match act {
        WindowAct::Click { .. } => pays,
        WindowAct::Press(press) => {
            !is_page_key(*press, target)
                || (pays && matches!(press.key, ControlKey::Enter | ControlKey::Space))
        }
        WindowAct::Scroll { .. } | WindowAct::Write(_) => false,
    };
    if is_refused {
        return Some(Permission::Refused);
    }
    // Une page peut déguiser un champ en curseur : après une flèche, Tab y accepterait une suggestion.
    if !is_text && target.is_adjustable && is_tab(act) {
        // Un accord de plus, jamais à la place d'un refus.
        let refused = permission(act, target) == Permission::Refused;
        return (!refused).then_some(Permission::Ask);
    }
    match (act, target.kind, &target.value) {
        (WindowAct::Click { button, times, .. }, TargetKind::Link, Some(address)) => {
            let is_simple = *button == MouseButton::Left && *times == 1;
            for_link(address, target, sites, is_simple)
        }
        (WindowAct::Press(press), TargetKind::Link, Some(address))
            if press.key == ControlKey::Enter =>
        {
            for_link(address, target, sites, false)
        }
        _ => None,
    }
}

const fn is_tab(act: &WindowAct) -> bool {
    matches!(
        act,
        WindowAct::Press(KeyPress {
            key: ControlKey::Tab,
            ..
        })
    )
}

/// Accord pour suivre un lien dont l'adresse se lit : libre vers une page d'un site déjà accepté. Une adresse qui
/// porte des données peut agir, comme ajouter au panier ou télécharger : elle se demande.
fn for_link(
    address: &str,
    target: &Target,
    sites: &Sites<'_>,
    is_simple: bool,
) -> Option<Permission> {
    let site = site_name(address)?;
    if is_refused(&site, sites.added) || names_program(&[address.to_owned()]) {
        return Some(Permission::Refused);
    }
    let is_page = (address.starts_with("https://") || address.starts_with("http://"))
        && !address.contains('?')
        && !names_program(&target.names);
    let is_free = is_simple
        && is_page
        && sites.known.contains(&site)
        && !is_foreign(target, sites)
        && names_harmless_action(&target.names);
    Some(if is_free {
        Permission::Granted
    } else {
        Permission::Ask
    })
}

/// Touches sans effet hors de la page. Dans un champ, les flèches haut et bas choisissent une suggestion du
/// navigateur : il remplirait le formulaire avec les données ou le mot de passe de l'utilisateur. Une page peut
/// présenter un champ comme autre chose : elles ne servent qu'aux listes, et la molette fait défiler.
fn is_page_key(press: KeyPress, target: &Target) -> bool {
    let is_text = matches!(target.kind, TargetKind::Text { .. });
    let is_list = !is_text && target.is_adjustable;
    match press.key {
        ControlKey::Character(letter) => {
            is_text && matches!(letter.to_ascii_lowercase(), 'a' | 'b' | 'i' | 'y' | 'z')
        }
        // Avec Ctrl, les touches de page changent d'onglet.
        ControlKey::Up | ControlKey::Down | ControlKey::PageUp | ControlKey::PageDown => {
            is_list && !press.ctrl
        }
        ControlKey::Space | ControlKey::Backspace | ControlKey::Delete => !press.ctrl || is_text,
        _ => true,
    }
}

/// Onglets, menus, téléchargements, extensions, données enregistrées : NEXUS ne fait qu'en sortir, par Échap. Tab
/// y accepterait une suggestion.
const fn for_surroundings(act: &WindowAct) -> Option<Permission> {
    match act {
        WindowAct::Press(KeyPress {
            key: ControlKey::Escape,
            ..
        }) => None,
        _ => Some(Permission::Refused),
    }
}

/// Dans la barre d'adresse, Tab et les flèches haut et bas passent d'une suggestion à l'autre : Entrée mènerait
/// ailleurs qu'à l'adresse montrée.
fn for_address_bar(act: &WindowAct, target: &Target, sites: &Sites<'_>) -> Option<Permission> {
    match act {
        WindowAct::Write(text) => {
            let is_field = matches!(target.kind, TargetKind::Text { .. }) && !target.is_password;
            is_field.then(|| for_address(text, sites.added))
        }
        WindowAct::Press(press) => {
            let is_plain = !press.ctrl && !press.shift;
            let is_known = match press.key {
                ControlKey::Character(letter) => letter.eq_ignore_ascii_case(&'a'),
                ControlKey::Enter
                | ControlKey::Escape
                | ControlKey::Space
                | ControlKey::Backspace
                | ControlKey::Delete => is_plain,
                ControlKey::Home | ControlKey::End | ControlKey::Left | ControlKey::Right => true,
                _ => false,
            };
            (!is_known).then_some(Permission::Refused)
        }
        WindowAct::Click { .. } | WindowAct::Scroll { .. } => None,
    }
}

/// Accord pour écrire `text` dans la barre d'adresse, ou y valider ce contenu ; Entrée se demande à part. N'y
/// passent que l'adresse d'un site d'Internet, et une recherche.
pub(super) fn for_address(text: &str, added: &[String]) -> Permission {
    // Le navigateur corrige « file; » en « file: », et lit « c| » comme un disque.
    if text.contains(|character: char| character.is_control() || "\\|;".contains(character)) {
        return Permission::Refused;
    }
    let bare = text.trim_start_matches(|character: char| !character.is_alphanumeric());
    // Avec et sans les signes de tête : « @ » en tête ouvre l'historique, et une barre oblique y est ignorée.
    if [text, bare]
        .iter()
        .any(|text| hides_site(text) || is_disguised(text))
    {
        return Permission::Refused;
    }
    let text = bare;
    if !is_address(text) {
        return Permission::Granted;
    }
    let is_allowed = site_name(text).is_some_and(|site| !is_refused(&site, added))
        && !names_program(&[text.to_owned()]);
    if is_allowed {
        Permission::Granted
    } else {
        Permission::Refused
    }
}

/// Vrai si le début de `text` a des signes que le navigateur lit autrement dans un nom de site : « @ » cache le
/// vrai nom, les autres deviennent des lettres ou des points ordinaires.
fn hides_site(text: &str) -> bool {
    let start = text.split(['/', '?', '#']).next().unwrap_or_default();
    let is_encoded = start
        .split('%')
        .skip(1)
        .any(|code| code.len() >= 2 && code.bytes().take(2).all(|byte| byte.is_ascii_hexdigit()));
    is_encoded
        || start.contains(|character: char| {
            matches!(character, '@' | '。' | '｡' | '\u{FF01}'..='\u{FF5E}')
        })
}

/// Vrai si des lettres, des points ou des signes invisibles cachent une adresse que le navigateur, lui, lira.
fn is_disguised(text: &str) -> bool {
    let start = text.split(['/', '?', '#']).next().unwrap_or_default();
    let read: String = start
        .chars()
        .filter(|character| !is_invisible(*character))
        .nfkc()
        .collect();
    // Un accent écrit en deux signes n'est pas un déguisement.
    let shown: String = start.nfc().collect();
    read != shown && (is_address(&read) || hides_site(&read))
}

/// Signes que le navigateur retire d'un nom de site.
const fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{AD}' | '\u{34F}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
            | '\u{1BCA0}'..='\u{1BCA3}' | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Vrai si le navigateur peut lire `text` comme une adresse plutôt qu'une recherche ; dans le doute, oui.
fn is_address(text: &str) -> bool {
    let start = text.split(['/', '?', '#']).next().unwrap_or_default();
    let (name, rest) = start.split_once(':').unwrap_or((start, ""));
    let name = name.trim_end();
    // Ni un protocole ni un nom de site n'ont d'espace. « météo: Lyon » n'est ni l'un, faute d'être en ASCII, ni
    // l'autre, faute de port.
    let is_phrase = name.contains(char::is_whitespace)
        || (!name.is_ascii() && !name.contains('.') && rest.starts_with(char::is_whitespace));
    let is_marked = start.contains(['.', ':'])
        || text.contains('/')
        || start.trim_end().eq_ignore_ascii_case("localhost");
    is_marked && !is_phrase
}
