//! Tests des règles propres au navigateur.

use std::collections::BTreeSet;

use super::browser::{Sites, for_address, for_browser};
use super::pilot::{MouseButton, PicturePoint, WindowAct};
use super::rules::{BrowserPart, ControlKey, KeyPress, Permission, Target, TargetKind};

fn known() -> &'static BTreeSet<String> {
    static KNOWN: std::sync::LazyLock<BTreeSet<String>> =
        std::sync::LazyLock::new(|| BTreeSet::from(["exemple.com".to_owned()]));
    &KNOWN
}

/// Tâche acceptée sur `exemple.com`.
fn sites() -> Sites<'static> {
    Sites {
        known: known(),
        added: &[],
    }
}

fn target(part: BrowserPart, kind: TargetKind, name: &str) -> Target {
    Target {
        names: vec![name.to_owned()],
        kind,
        is_password: false,
        is_adjustable: false,
        value: None,
        in_browser: true,
        part: Some(part),
    }
}

fn page() -> BrowserPart {
    BrowserPart::Page(vec!["https://exemple.com/".to_owned()])
}

const fn click(times: usize) -> WindowAct {
    WindowAct::Click {
        at: PicturePoint { x: 1, y: 1 },
        button: MouseButton::Left,
        times,
    }
}

const fn press(key: ControlKey) -> WindowAct {
    WindowAct::Press(KeyPress {
        key,
        ctrl: false,
        shift: false,
    })
}

#[test]
fn should_leave_page_to_common_rules_when_site_is_allowed() {
    // Arrange
    let button = target(page(), TargetKind::Control, "Envoyer");

    // Act
    let judged = for_browser(&click(1), &button, &sites());

    // Assert
    assert_eq!(judged, None);
}

#[test]
fn should_refuse_when_button_pays() {
    // Arrange
    let names = ["Payer 12 €", "Buy now", "Passer la commande", "Order now"];

    // Act
    let judged = names.map(|name| {
        let button = target(page(), TargetKind::Control, name);
        [click(1), press(ControlKey::Enter), press(ControlKey::Space)]
            .map(|act| for_browser(&act, &button, &sites()))
    });

    // Assert
    assert_eq!(judged, [[Some(Permission::Refused); 3]; 4]);
}

#[test]
fn should_refuse_when_element_is_in_a_refused_frame() {
    // Arrange
    let frame = BrowserPart::Page(vec![
        "https://js.stripe.com/v3".to_owned(),
        "https://exemple.com/".to_owned(),
    ]);
    let card = target(frame, TargetKind::Text { multiline: false }, "Numéro");

    // Act
    let judged = for_browser(&WindowAct::Write("1".to_owned()), &card, &sites());

    // Assert
    assert_eq!(judged, Some(Permission::Refused));
}

#[test]
fn should_only_leave_when_element_is_around_the_page() {
    // Arrange : un fichier téléchargé, dans la barre du navigateur.
    let download = target(BrowserPart::Other, TargetKind::Control, "Suivant");
    let acts = [
        click(1),
        press(ControlKey::Enter),
        press(ControlKey::Down),
        WindowAct::Write("a".to_owned()),
        // Tab accepterait une suggestion.
        press(ControlKey::Tab),
        press(ControlKey::Escape),
    ];

    // Act
    let judged = acts.map(|act| for_browser(&act, &download, &sites()));

    // Assert
    let refused = Some(Permission::Refused);
    assert_eq!(judged, [refused, refused, refused, refused, refused, None]);
}

#[test]
fn should_go_back_only_when_clicked_once() {
    // Arrange
    let back = target(BrowserPart::Navigation, TargetKind::Control, "Retour");

    // Act
    let judged = [1, 2].map(|times| for_browser(&click(times), &back, &sites()));

    // Assert
    assert_eq!(
        judged,
        [Some(Permission::Granted), Some(Permission::Refused)]
    );
}

#[test]
fn should_write_address_when_it_leads_to_a_site_or_a_search() {
    // Arrange
    let texts = [
        "exemple.com",
        "https://exemple.com/a:b",
        "exemple.com:8443/page",
        "météo Lyon demain",
        "météo: Lyon",
        "horaires 21:00",
        "exemple.com avis",
        "https://autre.fr",
        "recettes",
    ];

    // Act
    let judged = texts.map(|text| for_address(text, &[]));

    // Assert
    assert_eq!(judged, [Permission::Granted; 9]);
}

#[test]
fn should_refuse_address_when_it_leads_elsewhere() {
    // Arrange
    let texts = [
        "javascript:alert(1)",
        " JavaScript:1",
        "\u{200B}javascript:1",
        "data:text/html,a",
        "file:///C:/a",
        r"C:\a",
        r"\\serveur\partage",
        "chrome://settings",
        "ms-settings:privacy",
        "com.app.lien:ouvre",
        "localhost:3000",
        "exemple.com/setup.exe",
        "exemple.com\n",
        "javascript: alert(1)",
        "javascript;alert(1)",
        "file;//serveur/x",
        "c|/Users/a.txt",
        "192.168.1.1/reboot",
        "intranet/page",
        "http://localhost/",
        "paypal.com/envoyer",
        "https://a@exemple.com/",
        "a b:c@paypal.com/x",
        "@history banque",
        "ｐaypal.com/x",
        "paypal。com",
        "paypal%2Ecom",
        "Localhost",
        "ｌocalhost",
        "/a b:c@paypal.com",
        "/paypal%2Ecom",
        "/paypal。com",
        "évian:80",
    ];

    // Act
    let missed: Vec<_> = texts
        .into_iter()
        .filter(|text| for_address(text, &[]) != Permission::Refused)
        .collect();

    // Assert
    assert!(missed.is_empty(), "{missed:?}");
}

fn link(address: &str, name: &str) -> Target {
    let mut link = target(page(), TargetKind::Link, name);
    link.value = Some(address.to_owned());
    link
}

#[test]
fn should_judge_link_by_its_address_when_it_is_readable() {
    // Arrange
    let links = [
        link("https://exemple.com/suite", "Suite"),
        link("https://exemple.com/dl", "setup.exe"),
        link("https://exemple.com/panier?ajout=1", "Suite"),
        link("https://exemple.com/sortie", "Se déconnecter"),
        link("https://autre.fr/", "Suite"),
        link("https://exemple.com/setup.exe", "Suite"),
        link("https://paypal.com/", "Suite"),
        link("javascript:void(0)", "Suite"),
    ];

    // Act
    let judged = links.map(|link| for_browser(&click(1), &link, &sites()));

    // Assert
    assert_eq!(
        judged,
        [
            Some(Permission::Granted),
            Some(Permission::Ask),
            Some(Permission::Ask),
            Some(Permission::Ask),
            Some(Permission::Ask),
            Some(Permission::Refused),
            Some(Permission::Refused),
            None,
        ]
    );
}

#[test]
fn should_refuse_key_when_it_acts_outside_the_page() {
    // Arrange
    let ctrl = |key| {
        WindowAct::Press(KeyPress {
            key,
            ctrl: true,
            shift: false,
        })
    };
    let field = target(page(), TargetKind::Text { multiline: false }, "Prénom");
    let acts = [
        ctrl(ControlKey::Character('f')),
        ctrl(ControlKey::Character('s')),
        ctrl(ControlKey::Character('u')),
        ctrl(ControlKey::PageDown),
        // Le navigateur proposerait les données enregistrées.
        press(ControlKey::Down),
        press(ControlKey::PageDown),
    ];

    // Act
    let judged = acts.map(|act| for_browser(&act, &field, &sites()));

    // Assert
    assert_eq!(judged, [Some(Permission::Refused); 6]);
}

#[test]
fn should_never_choose_a_suggestion_when_in_the_address_bar() {
    // Arrange
    let bar = target(
        BrowserPart::AddressBar,
        TargetKind::Text { multiline: false },
        "",
    );
    let keys = [
        ControlKey::Tab,
        ControlKey::Down,
        ControlKey::Up,
        ControlKey::Enter,
    ];

    // Act
    let judged = keys.map(|key| for_browser(&press(key), &bar, &sites()));

    // Assert : Entrée suit les règles communes, qui demandent un accord.
    let refused = Some(Permission::Refused);
    assert_eq!(judged, [refused, refused, refused, None]);
}

/// Cadre d'un site que l'utilisateur n'a pas accepté, dans une page acceptée.
fn foreign_frame() -> BrowserPart {
    BrowserPart::Page(vec![
        "https://video.fr/".to_owned(),
        "https://exemple.com/".to_owned(),
    ])
}

#[test]
fn should_keep_refusing_when_frame_comes_from_another_site() {
    // Arrange
    let paste = target(foreign_frame(), TargetKind::Control, "Coller");
    let field = target(foreign_frame(), TargetKind::Text { multiline: false }, "");
    let cut = WindowAct::Press(KeyPress {
        key: ControlKey::Delete,
        ctrl: false,
        shift: true,
    });
    let unknown = target(foreign_frame(), TargetKind::Unknown, "");

    // Act
    let judged = [
        for_browser(&click(1), &paste, &sites()),
        for_browser(&cut, &field, &sites()),
        for_browser(&WindowAct::Write("a".to_owned()), &unknown, &sites()),
    ];

    // Assert
    assert_eq!(judged, [Some(Permission::Refused); 3]);
}

#[test]
fn should_ask_for_link_when_frame_comes_from_another_site() {
    // Arrange
    let mut link = link("https://exemple.com/suite", "Suite");
    link.part = Some(foreign_frame());

    // Act
    let judged = for_browser(&click(1), &link, &sites());

    // Assert
    assert_eq!(judged, Some(Permission::Ask));
}

#[test]
fn should_refuse_link_when_enter_leads_to_a_bank() {
    // Arrange
    let link = link("https://paypal.com/", "Suite");

    // Act
    let judged = for_browser(&press(ControlKey::Enter), &link, &sites());

    // Assert
    assert_eq!(judged, Some(Permission::Refused));
}

#[test]
fn should_refuse_arrow_when_field_may_pass_for_a_button() {
    // Arrange
    let mut list = target(page(), TargetKind::Control, "Pays");
    list.is_adjustable = true;
    let targets = [
        target(page(), TargetKind::Control, "Prénom"),
        target(page(), TargetKind::Unknown, ""),
        list,
    ];

    // Act
    let judged = targets.map(|target| for_browser(&press(ControlKey::Down), &target, &sites()));

    // Assert
    assert_eq!(
        judged,
        [Some(Permission::Refused), Some(Permission::Refused), None]
    );
}

#[test]
fn should_ask_for_tab_when_field_may_pass_for_a_slider() {
    // Arrange
    let mut slider = target(page(), TargetKind::Control, "Volume");
    slider.is_adjustable = true;
    let targets = [slider, target(page(), TargetKind::Control, "Suivant")];

    // Act
    let judged = targets.map(|target| for_browser(&press(ControlKey::Tab), &target, &sites()));

    // Assert
    assert_eq!(judged, [Some(Permission::Ask), None]);
}

#[test]
fn should_leave_refusal_to_common_rules_when_tab_is_forbidden_on_a_slider() {
    // Arrange
    let mut slider = target(page(), TargetKind::Control, "Volume");
    slider.is_adjustable = true;
    let change_tab = WindowAct::Press(KeyPress {
        key: ControlKey::Tab,
        ctrl: true,
        shift: false,
    });
    let mut password = slider.clone();
    password.is_password = true;

    // Act
    let judged = [
        for_browser(&change_tab, &slider, &sites()),
        for_browser(&press(ControlKey::Tab), &password, &sites()),
    ];

    // Assert
    assert_eq!(judged, [None, None]);
}

#[test]
fn should_refuse_address_when_letters_or_signs_disguise_it() {
    // Arrange
    let texts = [
        "localho\u{17F}t",
        "\u{1D425}ocalhost",
        "local\u{AD}host",
        "local\u{200B}host",
        "paypal\u{2024}com",
        "/paypal\u{2024}com",
        "local\u{E0100}host",
        "paypal\u{FE6A}2Ecom",
    ];

    // Act
    let judged = texts.map(|text| for_address(text, &[]));

    // Assert
    assert_eq!(judged, [Permission::Refused; 8]);
}

#[test]
fn should_allow_search_when_its_letters_are_unusual() {
    // Arrange
    let texts = [
        "re\u{301}cette crêpes",
        "surface en m²",
        "20 % de 50",
        "100% coton",
        "météo à Paris…",
    ];

    // Act
    let judged = texts.map(|text| for_address(text, &[]));

    // Assert
    assert_eq!(judged, [Permission::Granted; 5]);
}

#[test]
fn should_ask_when_frame_comes_from_another_site() {
    // Arrange
    let button = target(foreign_frame(), TargetKind::Control, "Suivant");

    // Act
    let judged = for_browser(&click(1), &button, &sites());

    // Assert
    assert_eq!(judged, Some(Permission::Ask));
}

#[test]
fn should_refuse_when_profile_refuses_the_site() {
    // Arrange
    let added = ["exemple.com".to_owned()];
    let sites = Sites {
        known: known(),
        added: &added,
    };
    let button = target(page(), TargetKind::Control, "Suivant");

    // Act
    let judged = [
        for_browser(&click(1), &button, &sites),
        Some(for_address("exemple.com", &added)),
    ];

    // Assert
    assert_eq!(judged, [Some(Permission::Refused); 2]);
}

#[test]
fn should_judge_search_field_as_address_when_tab_is_new() {
    // Arrange
    let tab = BrowserPart::Page(vec!["chrome://newtab/".to_owned()]);
    let field = target(tab, TargetKind::Text { multiline: false }, "Rechercher");

    // Act
    let judged = for_browser(
        &WindowAct::Write("javascript:alert(1)".to_owned()),
        &field,
        &sites(),
    );

    // Assert
    assert_eq!(judged, Some(Permission::Refused));
}
