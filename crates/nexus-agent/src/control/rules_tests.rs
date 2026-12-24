//! Ce que les règles accordent, demandent ou refusent.

use super::rules::*;

fn target(kind: TargetKind, name: &str) -> Target {
    Target {
        names: vec![name.to_owned()],
        kind,
        is_password: false,
        is_adjustable: false,
        value: None,
        in_browser: false,
        part: None,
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
    let permissions = [ControlKey::Delete, ControlKey::Space].map(|key| for_key(&file, alone(key)));

    // Assert
    assert_eq!(permissions, [Permission::Ask; 2]);
}
