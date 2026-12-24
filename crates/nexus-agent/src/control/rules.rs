//! Accord demandé pour une action, d'après l'élément qu'elle touche.

use super::words::{holds_place, names_clipboard, names_harmless_action, names_program};

/// Ce qu'une action demande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Comprise dans l'accord donné pour la tâche.
    Granted,
    /// Demande un accord de plus.
    Ask,
    /// Jamais faite.
    Refused,
}

/// Élément visé, tel que Windows le décrit. Ce qu'il dit est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    /// Son nom, puis celui du bouton qui le contient.
    pub names: Vec<String>,
    pub kind: TargetKind,
    pub is_password: bool,
    /// Liste déroulante, curseur ou nombre : la molette et les flèches en changent la valeur.
    pub is_adjustable: bool,
    /// Contenu d'un champ d'une ligne, ou adresse d'un lien, s'ils se lisent.
    pub value: Option<String>,
    /// La fenêtre est celle d'un navigateur : Entrée peut y envoyer un message.
    pub in_browser: bool,
    /// Partie du navigateur, si la fenêtre est celle de Chrome ou d'Edge.
    pub part: Option<BrowserPart>,
}

/// Partie d'un navigateur. Les adresses sont personnelles : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub enum BrowserPart {
    /// Dans une page. Adresses du cadre qui contient l'élément, puis de ce qui l'entoure, jusqu'à la page.
    Page(Vec<String>),
    AddressBar,
    /// Page précédente, page suivante ou recharger.
    Navigation,
    /// Onglets, menus, téléchargements, extensions, boîtes de dialogue.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// Champ où l'on peut écrire.
    Text { multiline: bool },
    /// Bouton ou case.
    Control,
    /// Lien : il peut ouvrir une page dans le navigateur.
    Link,
    /// Élément d'une liste, d'un arbre ou d'un tableau : un double-clic peut ouvrir un fichier.
    Item,
    /// L'application ne décrit pas ce qu'il y a là.
    Unknown,
}

/// Touche, avec Ctrl ou Maj. Alt et la touche Windows n'existent pas ici : elles changent de fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: ControlKey,
    pub ctrl: bool,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKey {
    Character(char),
    Enter,
    Tab,
    Escape,
    Space,
    Backspace,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

/// Accord pour cliquer `times` fois sur `target`.
#[must_use]
pub fn for_click(target: &Target, times: usize) -> Permission {
    match target.kind {
        // Cliquer dans un champ n'y place que le curseur.
        TargetKind::Text { .. } => Permission::Granted,
        _ if names_program(&target.names) => Permission::Refused,
        // Un fichier peut s'appeler « Copie du rapport ».
        TargetKind::Control if names_clipboard(&target.names) => Permission::Refused,
        TargetKind::Control | TargetKind::Item
            if times == 1
                && names_harmless_action(&target.names)
                && !target.names.iter().any(|name| holds_place(name)) =>
        {
            Permission::Granted
        }
        _ => Permission::Ask,
    }
}

/// Accord pour tourner la molette au-dessus de `target`.
#[must_use]
pub fn for_scroll(target: &Target) -> Permission {
    if target.is_adjustable {
        Permission::Ask
    } else {
        Permission::Granted
    }
}

/// Accord pour écrire `text` dans `target`.
#[must_use]
pub fn for_text(target: &Target, text: &str) -> Permission {
    if target.is_password {
        return Permission::Refused;
    }
    match target.kind {
        TargetKind::Text { multiline } => match (text.contains('\n'), multiline) {
            (false, false) => for_line(text),
            (false, true) => Permission::Granted,
            (true, true) => for_new_line(target),
            // Entrée y valide ou change de champ, peut-être vers un mot de passe : elle se demande à part.
            (true, false) => Permission::Refused,
        },
        _ if text.contains('\n') => Permission::Refused,
        // Un navigateur décrit ses champs. S'il ne le fait pas encore, ce peut être un mot de passe.
        TargetKind::Unknown if target.in_browser => Permission::Refused,
        // Hors d'un champ, une lettre peut être un raccourci : « e » archive un message dans Gmail.
        _ => Permission::Ask,
    }
}

/// Un champ d'une ligne peut nommer un fichier à enregistrer, ou contenir une formule de tableur, qui sait
/// envoyer des données.
pub(super) fn for_line(text: &str) -> Permission {
    if names_program(&[text.to_owned()]) {
        return Permission::Refused;
    }
    if holds_place(text) || text.trim_start().starts_with(['=', '+', '-', '@']) {
        Permission::Ask
    } else {
        Permission::Granted
    }
}

/// Accord pour appuyer sur `press`, `target` ayant le clavier.
#[must_use]
pub fn for_key(target: &Target, press: KeyPress) -> Permission {
    if target.is_password {
        return Permission::Refused;
    }
    let in_text = matches!(target.kind, TargetKind::Text { .. });
    match press.key {
        ControlKey::Character(character) => for_shortcut(character, press),
        ControlKey::Enter if press.ctrl => Permission::Ask,
        ControlKey::Enter => for_new_line(target),
        // Echap abandonne : une boîte, une recherche.
        // Avec Ctrl ou Maj, Échap ouvre le menu Démarrer ou un gestionnaire de tâches.
        ControlKey::Escape if press.ctrl || press.shift => Permission::Refused,
        ControlKey::Tab if press.ctrl => Permission::Refused,
        ControlKey::Escape | ControlKey::Tab => Permission::Granted,
        // Maj+Suppr coupe : le presse-papiers est à l'utilisateur.
        ControlKey::Delete if press.shift => Permission::Refused,
        ControlKey::Space | ControlKey::Backspace | ControlKey::Delete if in_text => {
            Permission::Granted
        }
        ControlKey::Space | ControlKey::Backspace | ControlKey::Delete => Permission::Ask,
        // D'une feuille ou d'un onglet à l'autre.
        ControlKey::PageUp | ControlKey::PageDown if press.ctrl => Permission::Ask,
        ControlKey::Home
        | ControlKey::End
        | ControlKey::PageUp
        | ControlKey::PageDown
        | ControlKey::Left
        | ControlKey::Right
        | ControlKey::Up
        | ControlKey::Down => for_scroll(target),
    }
}

/// Entrée ne fait qu'aller à la ligne dans un texte à plusieurs lignes, hors d'un navigateur.
fn for_new_line(target: &Target) -> Permission {
    if target.kind == (TargetKind::Text { multiline: true }) && !target.in_browser {
        Permission::Granted
    } else {
        Permission::Ask
    }
}

/// Vrai si `press` peut changer le contenu d'un champ.
pub(super) const fn edits(press: KeyPress) -> bool {
    matches!(
        press.key,
        ControlKey::Backspace
            | ControlKey::Delete
            | ControlKey::Space
            // Ces flèches peuvent remplacer le contenu par une suggestion.
            | ControlKey::Up
            | ControlKey::Down
            | ControlKey::PageUp
            | ControlKey::PageDown
            | ControlKey::Character('z' | 'y')
    )
}

/// Vrai si `press` laisse le contenu d'un champ en cours de rédaction : rien n'est encore validé.
pub(super) const fn keeps_editing(press: KeyPress) -> bool {
    edits(press) || matches!(press.key, ControlKey::Escape | ControlKey::Character('a'))
}

/// Raccourcis connus seulement. Le presse-papiers est à l'utilisateur : il peut contenir un mot de passe,
/// et NEXUS n'y touche pas.
const fn for_shortcut(character: char, press: KeyPress) -> Permission {
    if !press.ctrl || press.shift {
        return Permission::Refused;
    }
    match character.to_ascii_lowercase() {
        // Tout sélectionner, chercher, annuler, rétablir, gras, italique, souligné.
        'a' | 'f' | 'z' | 'y' | 'b' | 'i' | 'u' => Permission::Granted,
        // Enregistrer remplace un fichier.
        's' => Permission::Ask,
        _ => Permission::Refused,
    }
}
