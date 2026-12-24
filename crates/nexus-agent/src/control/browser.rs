//! Règles propres au navigateur (ADR-0023, D7), avant les règles communes.

use super::pilot::{MouseButton, WindowAct};
use super::rules::{BrowserPart, ControlKey, Permission, Target, TargetKind};
use super::sites::holds_refused;
use super::words::{names_payment, names_program};

/// Ce que le navigateur interdit ou permet d'emblée ; rien si les règles communes décident. `added` : sites que
/// le profil refuse en plus.
pub(super) fn for_browser(
    act: &WindowAct,
    target: &Target,
    added: &[String],
) -> Option<Permission> {
    match target.part.as_ref()? {
        BrowserPart::Page(pages) if holds_refused(pages, added) => Some(Permission::Refused),
        BrowserPart::Page(_) => for_page(act, target),
        BrowserPart::AddressBar => match act {
            WindowAct::Write(text) => Some(for_address(text)),
            _ => None,
        },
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

fn for_page(act: &WindowAct, target: &Target) -> Option<Permission> {
    let is_text = matches!(target.kind, TargetKind::Text { .. });
    let is_refused = match act {
        WindowAct::Click { .. } => !is_text && names_payment(&target.names),
        WindowAct::Press(press) => match press.key {
            ControlKey::Enter | ControlKey::Space => !is_text && names_payment(&target.names),
            // Chercher et enregistrer ouvrent une partie du navigateur où NEXUS n'agit pas.
            ControlKey::Character(letter) => matches!(letter.to_ascii_lowercase(), 'f' | 's'),
            _ => false,
        },
        WindowAct::Scroll { .. } | WindowAct::Write(_) => false,
    };
    is_refused.then_some(Permission::Refused)
}

/// Onglets, menus, téléchargements, extensions, mots de passe enregistrés : NEXUS ne fait qu'en sortir.
fn for_surroundings(act: &WindowAct) -> Option<Permission> {
    let is_leaving = matches!(
        act,
        WindowAct::Press(press) if matches!(press.key, ControlKey::Escape | ControlKey::Tab)
    );
    (!is_leaving).then_some(Permission::Refused)
}

/// Accord pour écrire `text` dans la barre d'adresse. Entrée, qui y mène, se demande à part.
pub(super) fn for_address(text: &str) -> Permission {
    if text.contains('\n') || names_program(&[text.to_owned()]) || opens_elsewhere(text) {
        Permission::Refused
    } else {
        Permission::Granted
    }
}

/// Vrai si `text` désigne autre chose qu'un site : du code (`javascript:`), un fichier, un réglage du navigateur
/// ou une autre application. Ses premiers signes ne comptent pas : le navigateur peut les ignorer.
fn opens_elsewhere(text: &str) -> bool {
    let text = text.trim_start_matches(|character: char| !character.is_ascii_alphanumeric());
    let start = text.split(['/', '?', '#']).next().unwrap_or_default();
    let Some((name, rest)) = start.split_once(':') else {
        return text.contains('\\');
    };
    let is_web = ["http", "https"]
        .iter()
        .any(|scheme| name.eq_ignore_ascii_case(scheme));
    // « exemple.com:8443 » est un site ; « localhost:3000 » n'en est pas un que NEXUS accepte.
    let is_port = !rest.is_empty() && rest.chars().all(|character| character.is_ascii_digit());
    !(is_web || (name.contains('.') && is_port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{KeyPress, PicturePoint};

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
        let judged = for_browser(&click(1), &button, &[]);

        // Assert
        assert_eq!(judged, None);
    }

    #[test]
    fn should_refuse_when_button_pays() {
        // Arrange
        let names = ["Payer 12 €", "Buy now", "Place your order", "Commander"];

        // Act
        let judged = names.map(|name| {
            let button = target(page(), TargetKind::Control, name);
            [click(1), press(ControlKey::Enter), press(ControlKey::Space)]
                .map(|act| for_browser(&act, &button, &[]))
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
        let judged = for_browser(&WindowAct::Write("1".to_owned()), &card, &[]);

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
            press(ControlKey::Escape),
            press(ControlKey::Tab),
        ];

        // Act
        let judged = acts.map(|act| for_browser(&act, &download, &[]));

        // Assert
        let refused = Some(Permission::Refused);
        assert_eq!(judged, [refused, refused, refused, refused, None, None]);
    }

    #[test]
    fn should_go_back_only_when_clicked_once() {
        // Arrange
        let back = target(BrowserPart::Navigation, TargetKind::Control, "Retour");

        // Act
        let judged = [1, 2].map(|times| for_browser(&click(times), &back, &[]));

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
        ];

        // Act
        let judged = texts.map(for_address);

        // Assert
        assert_eq!(judged, [Permission::Granted; 4]);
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
        ];

        // Act
        let missed: Vec<_> = texts
            .into_iter()
            .filter(|text| for_address(text) != Permission::Refused)
            .collect();

        // Assert
        assert!(missed.is_empty(), "{missed:?}");
    }
}
