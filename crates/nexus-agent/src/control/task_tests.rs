//! Tâche menée dans une fausse fenêtre, avec de fausses réponses de Claude.

use std::sync::Arc;

use nexus_core::MicroUsd;
use nexus_storage::{ActionOutcome, AppList};
use serde_json::json;

use super::test_scene::{
    PAGE, Scene, asking, asking_for, choose, click, done, editor, looking, send_button, typing,
    use_settings, with_input,
};
use super::test_window::FakeWindow;
use super::{CallReason, PilotError};
use crate::confirmation::ConfirmationAnswer;
use crate::settings::TurnSettings;
use crate::test_support::settings;

#[tokio::test]
async fn should_do_gestures_in_order_when_claude_asks() {
    // Arrange
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![
            asking(&[looking()]),
            asking(&[click(), typing("Bonjour")]),
            done(),
        ],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!((report.stopped, report.steps), (None, 2));
    assert_eq!(report.text, "C'est écrit.");
    assert_eq!(
        scene.window.log(),
        [
            "main prise",
            "image",
            "clic 0 0 ×1",
            "texte Bonjour",
            "image"
        ]
    );
}

#[tokio::test]
async fn should_send_only_task_when_it_starts() {
    // Arrange
    let scene = Scene::new(editor(), ConfirmationAnswer::Rejected, vec![done()]);

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let sent = scene.mock.requests()[0].json();
    assert_eq!(sent["messages"].as_array().map(Vec::len), Some(1));
    assert_eq!(sent["tools"].as_array().map(Vec::len), Some(1));
    assert_eq!(sent["tools"][0]["type"], "computer_toolset_20260801");
}

#[tokio::test]
async fn should_show_window_after_last_gesture_when_claude_did_not_ask() {
    // Arrange
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![asking(&[click(), typing("Bonjour")]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let results = scene.results(1);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["toolset_name"], "computer");
    assert!(!results[0].to_string().contains("base64"));
    assert!(results[1].to_string().contains("base64"));
}

#[tokio::test]
async fn should_skip_following_gestures_when_one_fails() {
    // Arrange
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![
            asking(&[("key", json!({ "text": "alt+Tab" })), typing("perdu")]),
            done(),
        ],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let results = scene.results(1);
    assert_eq!(
        [&results[0]["is_error"], &results[1]["is_error"]],
        [true; 2]
    );
    assert!(
        results[1]
            .to_string()
            .contains("Not executed: an earlier computer action")
    );
    assert_eq!(scene.window.log(), ["main prise"]);
}

#[tokio::test]
async fn should_ask_then_take_over_again_when_button_is_sensitive() {
    // Arrange
    let scene = Scene::new(
        send_button(),
        ConfirmationAnswer::Approved,
        vec![asking(&[click()]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let asked = scene.confirmer.requests();
    assert_eq!(asked[0].text.action, "tools.control.click");
    assert_eq!(asked[0].text.detail, "Envoyer");
    assert_eq!(scene.pilot.calls(), [CallReason::Sensitive]);
    assert_eq!(
        scene.window.log(),
        ["main prise", "main prise", "clic 0 0 ×1", "image"]
    );
}

#[tokio::test]
async fn should_end_task_when_user_refuses_a_button() {
    // Arrange
    let scene = Scene::new(
        send_button(),
        ConfirmationAnswer::Rejected,
        vec![asking(&[click()])],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(report.stopped.is_some());
    assert_eq!(scene.window.log(), ["main prise"]);
    assert_eq!(
        scene.audited(),
        [("use_application.click".to_owned(), ActionOutcome::NotRun)]
    );
}

#[tokio::test]
async fn should_never_write_when_field_is_a_password() {
    // Arrange
    let mut window = FakeWindow::showing(PAGE, "Mot de passe");
    window.target.is_password = true;
    let scene = Scene::new(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("secret")]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(scene.window.log(), ["main prise"]);
    assert!(scene.confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_record_intention_before_outcome_when_acting() {
    // Arrange
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![asking(&[typing("Bonjour")]), done()],
    );

    // Act
    scene.run().await.expect("tâche finie");

    // Assert
    let write = |outcome| ("use_application.write".to_owned(), outcome);
    assert_eq!(
        scene.audited(),
        [
            write(ActionOutcome::Started),
            write(ActionOutcome::Succeeded)
        ]
    );
}

#[tokio::test]
async fn should_stop_without_another_request_when_user_moves() {
    // Arrange
    let mut window = editor();
    window.failure = Some(PilotError::UserActive);
    let scene = Scene::new(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("Bonjour")])],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("touché"))
    );
    assert_eq!(scene.mock.requests().len(), 1);
}

#[tokio::test]
async fn should_tell_claude_when_target_changed() {
    // Arrange
    let mut window = editor();
    window.failure = Some(PilotError::Changed);
    let scene = Scene::new(
        window,
        ConfirmationAnswer::Approved,
        vec![asking(&[typing("Bonjour")]), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.stopped, None);
    assert_eq!(scene.results(1)[0]["is_error"], true);
}

#[tokio::test]
async fn should_say_nothing_when_emergency_stop_interrupts() {
    // Arrange
    let mut window = editor();
    let mut replies = vec![asking(&[typing("un"), typing("deux")])];
    replies.push(done());
    let mut scene = Scene::new(editor(), ConfirmationAnswer::Approved, replies);
    window.stop = Some(scene.context.side.cancel.clone());
    scene.window = Arc::new(window);

    // Act
    let report = scene.run().await;

    // Assert
    assert!(report.is_none());
    assert_eq!(scene.window.log(), ["main prise", "texte un"]);
}

#[tokio::test]
async fn should_ask_to_extend_when_spending_limit_is_reached() {
    // Arrange : 200 000 jetons lus par Opus 5.5 coûtent 0,80 $.
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Approved,
        vec![asking_for(&[looking()], 200_000), done()],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.stopped, None);
    assert_eq!(scene.pilot.calls(), [CallReason::Limit]);
    assert_eq!(
        scene.confirmer.requests()[0].text.action,
        "tools.control.extend"
    );
}

#[tokio::test]
async fn should_stop_when_user_does_not_extend() {
    // Arrange : 31 gestes, un de plus que la limite.
    let gestures = vec![typing("a"); 31];
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![asking(&gestures)],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("limite"))
    );
    assert_eq!(report.steps, 30);
}

#[tokio::test]
async fn should_send_nothing_when_monthly_budget_is_spent() {
    // Arrange
    let mut scene = Scene::new(editor(), ConfirmationAnswer::Approved, vec![]);
    // Baissé pendant la tâche : seuls les réglages le savent.
    use_settings(
        &mut scene.context,
        TurnSettings {
            monthly_budget: Some(MicroUsd::from_micros(0)),
            ..with_input()
        },
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(
        report
            .stopped
            .is_some_and(|reason| reason.contains("budget"))
    );
    assert!(scene.mock.requests().is_empty());
}

#[tokio::test]
async fn should_not_touch_window_when_app_is_also_blocked() {
    // Arrange
    let scene = Scene::new(editor(), ConfirmationAnswer::Approved, vec![]);
    choose(&scene.store, AppList::Blocked);

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(report.stopped.is_some());
    assert!(scene.window.log().is_empty());
}

#[tokio::test]
async fn should_not_touch_window_when_capability_is_withdrawn() {
    // Arrange
    let mut scene = Scene::new(editor(), ConfirmationAnswer::Approved, vec![]);
    use_settings(&mut scene.context, settings());

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert!(report.stopped.is_some());
    assert!(scene.window.log().is_empty());
}

#[tokio::test]
async fn should_press_each_time_when_key_repeats() {
    // Arrange
    let scene = Scene::new(
        editor(),
        ConfirmationAnswer::Rejected,
        vec![
            asking(&[("key", json!({ "text": "Down", "repeat": 3 }))]),
            done(),
        ],
    );

    // Act
    let report = scene.run().await.expect("tâche finie");

    // Assert
    assert_eq!(report.steps, 3);
}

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
