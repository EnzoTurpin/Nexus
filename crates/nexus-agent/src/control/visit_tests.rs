//! Tests d'une tâche menée dans un navigateur.

use std::collections::BTreeSet;

use nexus_storage::ActionOutcome;
use serde_json::json;

use super::test_scene::{Scene, asking, click, done, looking};
use super::test_window::FakeWindow;
use super::{BrowserPart, TargetKind};
use crate::confirmation::ConfirmationAnswer;

const HOME: &str = "https://www.exemple.com/";
const OTHER: &str = "https://autre.fr/";
const BANK: &str = "https://secure.paypal.com/";

/// Tâche dont l'adresse se lit après deux lectures vides : la page se chargeait.
#[tokio::test(start_paused = true)]
async fn should_wait_when_page_is_still_loading() {
    // Arrange
    let window = browser(&[HOME]);
    *window.pages.lock().expect("verrou libre") =
        vec![Vec::new(), Vec::new(), vec![HOME.to_owned()]];
    let scene = scene(window, ConfirmationAnswer::Rejected, vec![done()]);

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.stopped, None);
}

#[tokio::test]
async fn should_send_no_image_when_site_never_stays_the_same() {
    // Arrange : départ, puis un nouveau site après chacune des trois images.
    let addresses = [
        HOME,
        HOME,
        "https://a.fr/",
        "https://a.fr/",
        "https://b.fr/",
        "https://b.fr/",
        "https://c.fr/",
    ];
    let scene = scene(
        browser(&addresses),
        ConfirmationAnswer::Approved,
        vec![asking(&[looking()]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(scene.results(1)[0]["is_error"], true);
    assert!(!scene.results(1)[0].to_string().contains("base64"));
}

#[tokio::test]
async fn should_show_destination_when_address_is_confirmed() {
    // Arrange : rien n'a été écrit, l'adresse était déjà là.
    let mut window = browser(&[HOME]);
    window.target.kind = TargetKind::Text { multiline: false };
    window.target.part = Some(BrowserPart::AddressBar);
    window.target.value = Some("autre.fr/page".to_owned());
    let enter = ("key", json!({ "text": "Return" }));
    let scene = scene(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[enter]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let asked = scene.confirmer.requests();
    assert_eq!(asked[0].text.replaced.as_deref(), Some("autre.fr/page"));
}

/// Navigateur dont la barre d'adresse a le clavier et contient `value`.
fn address_bar(value: Option<&str>) -> FakeWindow {
    let mut window = browser(&[HOME]);
    window.target.kind = TargetKind::Text { multiline: false };
    window.target.part = Some(BrowserPart::AddressBar);
    window.target.value = value.map(str::to_owned);
    window
}

#[tokio::test]
async fn should_refuse_enter_when_address_is_too_long_to_be_read() {
    // Arrange
    let enter = ("key", json!({ "text": "Return" }));
    let scene = scene(
        address_bar(None),
        ConfirmationAnswer::Approved,
        vec![asking(&[enter]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 0);
    assert!(scene.confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_show_real_address_when_it_was_shortened_after_writing() {
    // Arrange
    let write = ("type", json!({ "text": "wikipedia.org" }));
    let enter = ("key", json!({ "text": "Return" }));
    let scene = scene(
        address_bar(Some("ipedia.org")),
        ConfirmationAnswer::Approved,
        vec![asking(&[write, enter]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let asked = scene.confirmer.requests();
    assert_eq!(
        asked[0].text.replaced.as_deref(),
        Some("wikipedia.org\nipedia.org")
    );
}

#[tokio::test]
async fn should_judge_whole_address_when_written_in_a_new_tab() {
    // Arrange : chaque morceau passe seul.
    let mut window = address_bar(Some("javascript:alert(1)"));
    window.target.part = Some(BrowserPart::Page(vec!["chrome://newtab/".to_owned()]));
    let enter = ("key", json!({ "text": "Return" }));
    let scene = scene(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[enter]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 0);
    assert!(scene.confirmer.requests().is_empty());
}

/// Navigateur qui montre tour à tour `addresses`, une par lecture, puis garde la dernière.
fn browser(addresses: &[&str]) -> FakeWindow {
    let mut window = FakeWindow::showing(TargetKind::Control, "Suivant");
    window.target.in_browser = true;
    window.target.part = Some(BrowserPart::Page(vec![HOME.to_owned()]));
    let pages = window.pages.get_mut().expect("verrou libre");
    *pages = addresses
        .iter()
        .map(|&address| vec![address.to_owned()])
        .collect();
    window
}

/// Tâche acceptée sur `exemple.com`.
fn scene(
    window: FakeWindow,
    answer: ConfirmationAnswer,
    replies: Vec<anthropic::types::beta::messages::BetaMessage>,
) -> Scene {
    let mut scene = Scene::new(window, answer, replies);
    scene.sites = Some(BTreeSet::from(["exemple.com".to_owned()]));
    scene
}

#[tokio::test]
async fn should_ask_nothing_when_site_stays_the_same() {
    // Arrange
    let scene = scene(
        browser(&[HOME, "https://exemple.com/page?2"]),
        ConfirmationAnswer::Rejected,
        vec![asking(&[click()]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!((report.stopped, report.steps), (None, 1));
    assert!(scene.confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_ask_for_new_site_before_showing_it_to_claude() {
    // Arrange : la page change après la première lecture.
    let scene = scene(
        browser(&[HOME, OTHER]),
        ConfirmationAnswer::Rejected,
        vec![asking(&[looking()]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("autre site"))
    );
    let asked = scene.confirmer.requests();
    assert_eq!(asked[0].text.action, "tools.control.visit");
    assert_eq!(asked[0].text.detail, "autre.fr");
    assert!(!scene.window.log().contains(&"image".to_owned()));
    assert_eq!(
        scene.audited(),
        [("use_application.visit".to_owned(), ActionOutcome::NotRun)]
    );
}

#[tokio::test]
async fn should_throw_image_away_when_page_changes_while_it_is_taken() {
    // Arrange : départ, avant l'image, puis un autre site juste après.
    let scene = scene(
        browser(&[HOME, HOME, OTHER]),
        ConfirmationAnswer::Approved,
        vec![asking(&[looking()]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let images = scene.window.log();
    assert_eq!(images.iter().filter(|event| *event == "image").count(), 2);
    assert_eq!(scene.confirmer.requests().len(), 1);
}

#[tokio::test]
async fn should_not_click_when_site_was_just_accepted() {
    // Arrange : Claude a visé dans la page d'avant.
    let scene = scene(
        browser(&[HOME, OTHER]),
        ConfirmationAnswer::Approved,
        vec![asking(&[click()]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 0);
    assert_eq!(scene.results(1)[0]["is_error"], true);
}

#[tokio::test]
async fn should_not_click_when_element_belongs_to_another_site() {
    // Arrange : la page change entre la lecture de l'adresse et celle du bouton.
    let mut window = browser(&[HOME]);
    window.target.part = Some(BrowserPart::Page(vec![OTHER.to_owned()]));
    let scene = scene(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[click()]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 0);
}

#[tokio::test]
async fn should_stop_without_asking_when_site_is_a_bank() {
    // Arrange
    let scene = scene(
        browser(&[HOME, BANK]),
        ConfirmationAnswer::Approved,
        vec![asking(&[looking()])],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("banque"))
    );
    assert!(scene.confirmer.requests().is_empty());
    assert!(!scene.window.log().contains(&"image".to_owned()));
}

#[tokio::test]
async fn should_stop_when_profile_refuses_the_site() {
    // Arrange : refusé pendant la tâche, alors que le site était accepté.
    let scene = scene(browser(&[HOME]), ConfirmationAnswer::Approved, vec![]);
    scene
        .store
        .lock()
        .expect("verrou libre")
        .refuse_site_for_tests("exemple.com");

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("refuse"))
    );
    assert!(scene.mock.requests().is_empty());
}

#[tokio::test(start_paused = true)]
async fn should_stop_when_address_stays_unreadable() {
    // Arrange
    let scene = scene(
        browser(&["file:///C:/note.html"]),
        ConfirmationAnswer::Approved,
        vec![],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("adresse"))
    );
    assert!(scene.mock.requests().is_empty());
}

#[tokio::test]
async fn should_refuse_address_when_pieces_make_code() {
    // Arrange : chaque morceau passe seul, Entrée relit le champ entier.
    let mut window = browser(&[HOME]);
    window.target.kind = TargetKind::Text { multiline: false };
    window.target.part = Some(BrowserPart::AddressBar);
    window.target.value = Some("javascript:alert(1)".to_owned());
    let typing = |text: &str| ("type", json!({ "text": text }));
    let enter = ("key", json!({ "text": "Return" }));
    let scene = scene(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("javascript"), typing("x"), enter]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 2);
    assert_eq!(scene.results(1)[2]["is_error"], true);
    assert!(scene.confirmer.requests().is_empty());
}
