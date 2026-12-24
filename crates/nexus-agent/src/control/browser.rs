//! Règles propres au navigateur (ADR-0023, D7), avant les règles communes. Une page peut mentir sur ses noms, et
//! le navigateur a des raccourcis partout : ce qui n'est pas prévu ici est refusé.

use std::collections::BTreeSet;

use super::pilot::{MouseButton, WindowAct};
use super::rules::{BrowserPart, ControlKey, KeyPress, Permission, Target, TargetKind};
use super::sites::{holds_refused, is_new_tab, is_refused, site_name};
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
        BrowserPart::Page(pages) if pages.last().is_some_and(|page| is_new_tab(page)) => {
            for_address_bar(act, sites)
        }
        BrowserPart::Page(pages) => for_page(act, target, sites).or_else(|| {
            // Un cadre vient souvent d'un autre site que la page acceptée.
            let is_foreign = pages
                .iter()
                .filter_map(|page| site_name(page))
                .any(|site| !sites.known.contains(&site));
            let is_leaving = matches!(act, WindowAct::Scroll { .. }) || is_exit(act);
            (is_foreign && !is_leaving).then_some(Permission::Ask)
        }),
        BrowserPart::AddressBar => for_address_bar(act, sites),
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

fn for_page(act: &WindowAct, target: &Target, sites: &Sites<'_>) -> Option<Permission> {
    let is_text = matches!(target.kind, TargetKind::Text { .. });
    let pays = !is_text && names_payment(&target.names);
    let is_refused = match act {
        WindowAct::Click { .. } => pays,
        WindowAct::Press(press) => {
            !is_page_key(*press, is_text)
                || (pays && matches!(press.key, ControlKey::Enter | ControlKey::Space))
        }
        WindowAct::Scroll { .. } | WindowAct::Write(_) => false,
    };
    if is_refused {
        return Some(Permission::Refused);
    }
    match (act, target.kind, &target.value) {
        (WindowAct::Click { button, times, .. }, TargetKind::Link, Some(address)) => {
            let is_simple = *button == MouseButton::Left && *times == 1;
            for_link(address, target, sites, is_simple)
        }
        _ => None,
    }
}

/// Accord pour suivre un lien dont l'adresse se lit : libre vers un site déjà accepté.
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
    let is_free = is_simple && sites.known.contains(&site) && names_harmless_action(&target.names);
    Some(if is_free {
        Permission::Granted
    } else {
        Permission::Ask
    })
}

/// Touches sans effet hors de la page. Dans un champ, les flèches haut et bas choisissent une suggestion du
/// navigateur : il remplirait le formulaire avec les données ou le mot de passe de l'utilisateur.
fn is_page_key(press: KeyPress, is_text: bool) -> bool {
    match press.key {
        ControlKey::Character(letter) => {
            is_text && matches!(letter.to_ascii_lowercase(), 'a' | 'b' | 'i' | 'y' | 'z')
        }
        ControlKey::Up | ControlKey::Down => !is_text && !press.ctrl,
        // Avec Ctrl, elles changent d'onglet.
        ControlKey::PageUp | ControlKey::PageDown => !is_text && !press.ctrl,
        ControlKey::Space | ControlKey::Backspace | ControlKey::Delete => !press.ctrl || is_text,
        _ => true,
    }
}

const fn is_exit(act: &WindowAct) -> bool {
    matches!(
        act,
        WindowAct::Press(KeyPress {
            key: ControlKey::Escape | ControlKey::Tab,
            ..
        })
    )
}

/// Onglets, menus, téléchargements, extensions, mots de passe enregistrés : NEXUS ne fait qu'en sortir.
const fn for_surroundings(act: &WindowAct) -> Option<Permission> {
    if is_exit(act) {
        None
    } else {
        Some(Permission::Refused)
    }
}

/// Dans la barre d'adresse, Tab et les flèches haut et bas passent d'une suggestion à l'autre : Entrée mènerait
/// ailleurs qu'à l'adresse montrée.
fn for_address_bar(act: &WindowAct, sites: &Sites<'_>) -> Option<Permission> {
    match act {
        WindowAct::Write(text) => Some(for_address(text, sites.added)),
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
    let text = text.trim_start_matches(|character: char| !character.is_alphanumeric());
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

/// Vrai si le navigateur peut lire `text` comme une adresse plutôt qu'une recherche ; dans le doute, oui.
fn is_address(text: &str) -> bool {
    let start = text.split(['/', '?', '#']).next().unwrap_or_default();
    // Un protocole ou un nom de site n'a ni espace, ni accent avant ses deux-points.
    let name = start.split(':').next().unwrap_or_default().trim_end();
    let is_phrase = name.contains(|character: char| {
        character.is_whitespace() || (character.is_alphabetic() && !character.is_ascii())
    });
    let is_marked = start.contains(['.', ':', '@']) || text.contains('/');
    is_marked && !(is_phrase && !name.contains("://"))
}
