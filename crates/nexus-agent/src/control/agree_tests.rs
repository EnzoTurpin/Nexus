//! Ce que l'utilisateur voit avant un geste sensible, et ce qui l'en empêche.

use serde_json::json;

use super::test_scene::{Scene, asking, click, done, editor, send_button, typing};
use super::test_window::FakeWindow;
use super::{PilotError, TargetKind};
use crate::confirmation::ConfirmationAnswer;

#[tokio::test]
async fn should_show_what_was_written_when_a_key_is_sensitive() {
    // Arrange
    let save = ("key", json!({ "text": "ctrl+s" }));
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("Bonjour"), save.clone(), save]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert : montré une fois, il n'est plus à revoir.
    let shown: Vec<_> = scene
        .confirmer
        .requests()
        .into_iter()
        .map(|asked| asked.text.replaced)
        .collect();
    assert_eq!(shown, [Some("Bonjour".to_owned()), None]);
}

#[tokio::test]
async fn should_ask_when_unseen_text_would_not_fit_in_the_box() {
    // Arrange
    let page = "a".repeat(1_000);
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Approved,
        vec![asking(&vec![typing(&page); 6]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(scene.confirmer.requests().len(), 1);
}

#[tokio::test]
async fn should_not_ask_when_user_already_moved() {
    // Arrange
    let mut window = send_button();
    window.moved = Some(PilotError::UserActive);
    let scene = Scene::new(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[click()])],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("touché"))
    );
    assert!(scene.confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_send_nothing_when_window_cannot_be_taken_over() {
    // Arrange
    let mut window = editor();
    window.refusal = Some(PilotError::Covered);
    let scene = Scene::new(window, ConfirmationAnswer::Approved, vec![]);

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("devant"))
    );
    assert!(scene.mock.requests().is_empty());
}

#[tokio::test]
async fn should_say_gesture_is_done_when_only_the_picture_fails() {
    // Arrange
    let mut window = editor();
    window.blind = Some(PilotError::Unavailable);
    let scene = Scene::new(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("Bonjour")]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        scene.results(1)[0]
            .to_string()
            .contains("OK, mais sans image")
    );
}

#[tokio::test]
async fn should_count_each_press_when_keys_repeat() {
    // Arrange : 40 appuis en deux gestes.
    let down = ("key", json!({ "text": "Down", "repeat": 20 }));
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![asking(&[down.clone(), down])],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 30);
}

/// Champ d'une ligne qui contient `value` après la saisie.
fn line_holding(value: &str) -> FakeWindow {
    let mut window = FakeWindow::showing(TargetKind::Text { multiline: false }, "Nom");
    window.target.value = Some(value.to_owned());
    window
}

fn tab() -> (&'static str, serde_json::Value) {
    ("key", json!({ "text": "Tab" }))
}

#[tokio::test]
async fn should_not_leave_field_when_pieces_make_a_program() {
    // Arrange : chaque morceau est anodin.
    let scene = Scene::new(
        line_holding("x.bat"),
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("x.b"), typing("at"), tab()]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(scene.results(1)[2]["is_error"], true);
    assert!(scene.confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_show_whole_field_when_pieces_make_a_formula() {
    // Arrange
    let formula = "=WEBSERVICE(A1)";
    let scene = Scene::new(
        line_holding(formula),
        ConfirmationAnswer::Approved,
        vec![
            asking(&[typing("a=WEB"), typing("SERVICE(A1)"), tab()]),
            done(),
        ],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let shown = scene.confirmer.requests()[0].text.replaced.clone();
    assert!(shown.is_some_and(|text| text.ends_with(formula)));
}

#[tokio::test]
async fn should_read_field_again_when_arrow_may_have_changed_it() {
    // Arrange
    let down = ("key", json!({ "text": "Down" }));
    let scene = Scene::new(
        line_holding("x.bat"),
        ConfirmationAnswer::Approved,
        vec![asking(&[down, tab()]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(scene.results(1)[1]["is_error"], true);
}
