//! Tâche menée dans une fausse fenêtre, avec de fausses réponses de Claude.

use std::sync::Arc;

use anthropic::types::beta::messages::BetaMessage;
use nexus_core::MicroUsd;
use nexus_storage::{ActionOutcome, AppList};
use serde_json::{Value, json};

use super::test_scene::{PAGE, Scene, choose, use_settings};
use super::test_window::FakeWindow;
use super::{CallReason, PilotError, TargetKind};
use crate::confirmation::ConfirmationAnswer;
use crate::test_support::{reply, settings};

/// Réponse de Claude qui demande `gestures`, dans l'ordre, pour `input_tokens` jetons lus.
fn asking_for(gestures: &[(&str, Value)], input_tokens: u64) -> BetaMessage {
    let calls: Vec<Value> = gestures
        .iter()
        .enumerate()
        .map(|(index, (name, input))| {
            json!({ "type": "tool_use", "id": format!("toolu_{index}"), "name": name,
                    "toolset_name": "computer", "input": input })
        })
        .collect();
    serde_json::from_value(json!({
        "id": "msg_test", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": calls, "stop_reason": "tool_use", "stop_sequence": null,
        "usage": { "input_tokens": input_tokens, "output_tokens": 100 }
    }))
    .expect("message valide")
}

fn asking(gestures: &[(&str, Value)]) -> BetaMessage {
    asking_for(gestures, 1_000)
}

fn done() -> BetaMessage {
    reply("C'est écrit.", "end_turn")
}

fn typing(text: &str) -> (&'static str, Value) {
    ("type", json!({ "text": text }))
}

fn looking() -> (&'static str, Value) {
    ("screenshot", json!({}))
}

fn editor() -> FakeWindow {
    FakeWindow::showing(PAGE, "Éditeur")
}

fn send_button() -> FakeWindow {
    FakeWindow::showing(TargetKind::Control, "Envoyer")
}

fn click() -> (&'static str, Value) {
    ("left_click", json!({ "coordinate": [0, 0] }))
}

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
    scene.context.side.monthly_budget = Some(MicroUsd::from_micros(0));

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
