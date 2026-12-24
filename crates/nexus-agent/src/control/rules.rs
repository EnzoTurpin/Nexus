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
    /// Contenu d'un champ d'une ligne, s'il se lit.
    pub value: Option<String>,
    /// La fenêtre est celle d'un navigateur : Entrée peut y envoyer un message.
    pub in_browser: bool,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn target(kind: TargetKind, name: &str) -> Target {
        Target {
            names: vec![name.to_owned()],
            kind,
            is_password: false,
            is_adjustable: false,
            value: None,
            in_browser: false,
        }
    }

    const PAGE: TargetKind = TargetKind::Text { multiline: true };
    const LINE: TargetKind = TargetKind::Text { multiline: false };

    const fn alone(key: ControlKey) -> KeyPress {
        KeyPress {
            key,
            ctrl: false,
            shift: false,
        }
    }

    const fn with_ctrl(key: ControlKey) -> KeyPress {
        KeyPress {
            key,
            ctrl: true,
            shift: false,
        }
    }

    #[test]
    fn should_click_alone_when_button_is_harmless() {
        assert_eq!(
            for_click(&target(TargetKind::Control, "Suivant"), 1),
            Permission::Granted
        );
    }

    #[test]
    fn should_ask_when_button_sends_something() {
        assert_eq!(
            for_click(&target(TargetKind::Control, "Envoyer le message"), 1),
            Permission::Ask
        );
    }

    #[test]
    fn should_ask_when_picture_belongs_to_sensitive_button() {
        // Arrange
        let mut icon = target(TargetKind::Control, "Icône");
        icon.names.push("Payer maintenant".to_owned());

        // Act
        let permission = for_click(&icon, 1);

        // Assert
        assert_eq!(permission, Permission::Ask);
    }

    #[test]
    fn should_ask_when_nothing_describes_the_target() {
        assert_eq!(
            for_click(&target(TargetKind::Unknown, "Ma page"), 1),
            Permission::Ask
        );
    }

    #[test]
    fn should_place_cursor_alone_when_field_name_sounds_sensitive() {
        assert_eq!(
            for_click(&target(LINE, "Message à envoyer"), 1),
            Permission::Granted
        );
    }

    #[test]
    fn should_write_alone_when_field_holds_one_line() {
        assert_eq!(for_text(&target(LINE, ""), "Bonjour"), Permission::Granted);
    }

    #[test]
    fn should_refuse_when_new_line_may_lead_to_a_password() {
        assert_eq!(
            for_text(&target(LINE, "Identifiant"), "jean\nsecret"),
            Permission::Refused
        );
    }

    #[test]
    fn should_refuse_to_write_when_browser_hides_the_field() {
        // Arrange
        let mut page = target(TargetKind::Unknown, "");
        page.in_browser = true;

        // Act
        let permission = for_text(&page, "secret");

        // Assert
        assert_eq!(permission, Permission::Refused);
    }

    #[test]
    fn should_ask_when_double_click_may_open_a_file() {
        // Arrange
        let file = target(TargetKind::Item, "facture");

        // Act
        let permissions = [1, 2].map(|times| for_click(&file, times));

        // Assert
        assert_eq!(permissions, [Permission::Granted, Permission::Ask]);
    }

    #[test]
    fn should_never_click_when_target_is_a_program() {
        assert_eq!(
            for_click(&target(TargetKind::Item, "facture.pdf.exe"), 1),
            Permission::Refused
        );
    }

    #[test]
    fn should_ask_when_new_line_goes_to_a_browser() {
        // Arrange : une messagerie en ligne envoie sur Entrée.
        let mut page = target(PAGE, "");
        page.in_browser = true;

        // Act
        let permission = for_text(&page, "Bonjour\n");

        // Assert
        assert_eq!(permission, Permission::Ask);
    }

    #[test]
    fn should_ask_when_letters_may_be_shortcuts() {
        assert_eq!(
            for_text(&target(TargetKind::Control, "Boîte de réception"), "e"),
            Permission::Ask
        );
    }

    #[test]
    fn should_never_type_when_field_is_a_password() {
        // Arrange
        let mut password = target(LINE, "Mot de passe");
        password.is_password = true;

        // Act
        let permissions = [
            for_text(&password, "secret"),
            for_key(&password, alone(ControlKey::Enter)),
        ];

        // Assert
        assert_eq!(permissions, [Permission::Refused; 2]);
    }

    #[test]
    fn should_judge_each_key_when_editing_a_page() {
        // Arrange
        let page = target(PAGE, "Éditeur");
        let cases = [
            (alone(ControlKey::Enter), Permission::Granted),
            (alone(ControlKey::Delete), Permission::Granted),
            (with_ctrl(ControlKey::Enter), Permission::Ask),
            (with_ctrl(ControlKey::Tab), Permission::Refused),
            (with_ctrl(ControlKey::Escape), Permission::Refused),
            (
                KeyPress {
                    key: ControlKey::Escape,
                    ctrl: false,
                    shift: true,
                },
                Permission::Refused,
            ),
            (with_ctrl(ControlKey::Character('a')), Permission::Granted),
            (with_ctrl(ControlKey::Character('s')), Permission::Ask),
            (with_ctrl(ControlKey::Character('v')), Permission::Refused),
            (with_ctrl(ControlKey::Character('w')), Permission::Refused),
            (alone(ControlKey::Character('a')), Permission::Refused),
        ];

        // Act
        let judged = cases.map(|(press, _)| for_key(&page, press));

        // Assert
        assert_eq!(judged, cases.map(|(_, expected)| expected));
    }

    #[test]
    fn should_judge_line_when_it_may_name_a_file_or_a_formula() {
        // Arrange
        let field = target(LINE, "Nom du fichier");
        let texts = [
            r"C:\Users\a\note.txt",
            "=WEBSERVICE(A1)",
            "x.bat",
            "note.txt",
        ];

        // Act
        let judged = texts.map(|text| for_text(&field, text));

        // Assert
        assert_eq!(
            judged,
            [
                Permission::Ask,
                Permission::Ask,
                Permission::Refused,
                Permission::Granted
            ]
        );
    }

    #[test]
    fn should_ask_when_link_may_open_a_page() {
        // Arrange
        let targets = [
            target(TargetKind::Link, "Suivant"),
            target(TargetKind::Control, "exemple https://exemple.com"),
        ];

        // Act
        let judged = targets.map(|target| for_click(&target, 1));

        // Assert
        assert_eq!(judged, [Permission::Ask; 2]);
    }

    #[test]
    fn should_never_touch_clipboard_when_asked_by_click_or_key() {
        // Arrange
        let cut = KeyPress {
            key: ControlKey::Delete,
            ctrl: false,
            shift: true,
        };

        // Act
        let judged = [
            for_click(&target(TargetKind::Control, "Coller"), 1),
            for_key(&target(PAGE, ""), cut),
        ];

        // Assert
        assert_eq!(judged, [Permission::Refused; 2]);
    }

    #[test]
    fn should_ask_when_wheel_or_arrow_changes_a_value() {
        // Arrange
        let mut quantity = target(TargetKind::Control, "Quantité");
        quantity.is_adjustable = true;

        // Act
        let judged = [
            for_scroll(&quantity),
            for_key(&quantity, alone(ControlKey::Down)),
            for_scroll(&target(PAGE, "")),
        ];

        // Assert
        assert_eq!(
            judged,
            [Permission::Ask, Permission::Ask, Permission::Granted]
        );
    }

    #[test]
    fn should_ask_when_delete_key_goes_outside_a_field() {
        // Arrange : dans l'Explorateur, Suppr met un fichier à la corbeille.
        let file = target(TargetKind::Control, "photo.jpg");

        // Act
        let permissions =
            [ControlKey::Delete, ControlKey::Space].map(|key| for_key(&file, alone(key)));

        // Assert
        assert_eq!(permissions, [Permission::Ask; 2]);
    }
}
