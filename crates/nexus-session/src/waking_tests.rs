//! Tests de l'appel « Nexus », avec un micro et un haut-parleur simulés.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::SessionError;
use crate::ipc::WakeStateDto;
use crate::test_support::{Harness, pin, unlocked_harness};
use crate::voice::VoiceError;
use crate::voice_fakes::{FakeEngine, engine, recording, seen};
use crate::waking::WakeCall;

/// Profil ouvert, voix et appel activés, interface branchée.
struct Awake {
    harness: Harness,
    received: Arc<Mutex<Vec<Value>>>,
    engine: Arc<FakeEngine>,
}

async fn awake_with(engine: FakeEngine) -> Awake {
    let harness = unlocked_harness().await;
    let core = &harness.core;
    core.set_voice_enabled(pin(), true).await.expect("voix");
    core.set_wake_enabled(pin(), true).await.expect("appel");
    let (sink, received) = recording();
    core.watch_voice(sink).await.expect("branchée");
    Awake {
        harness,
        received,
        engine: Arc::new(engine),
    }
}

/// Même chose, micro déjà ouvert.
async fn listening() -> Awake {
    let awake = awake_with(engine()).await;
    awake.tend().await;
    awake
}

impl Awake {
    async fn tend_while(&self, away: bool) -> Option<WakeStateDto> {
        let engine = Arc::clone(&self.engine);
        let tended = self.harness.core.tend_waking(engine, away, "Oui ?").await;
        tended.expect("passage réussi")
    }

    async fn tend(&self) -> Option<WakeStateDto> {
        self.tend_while(false).await
    }

    fn microphones(&self) -> usize {
        self.engine.open.load(Ordering::SeqCst)
    }

    fn hear(&self, call: WakeCall) {
        self.engine.wake.end(Ok(call));
    }
}

fn request() -> WakeCall {
    WakeCall::Request("quelle heure est-il ?".to_owned())
}

#[tokio::test]
async fn should_open_microphone_and_show_it_when_call_enabled() {
    // Arrange
    let awake = awake_with(engine()).await;

    // Act
    let state = awake.tend().await;

    // Assert
    assert_eq!(
        (state, awake.microphones()),
        (Some(WakeStateDto::Listening), 1)
    );
    assert_eq!(
        seen(&awake.received),
        [json!({ "kind": "waking", "state": "listening" })]
    );
}

#[tokio::test]
async fn should_keep_microphone_closed_when_call_not_enabled() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .set_voice_enabled(pin(), true)
        .await
        .expect("voix");
    let engine = Arc::new(engine());

    // Act
    let state = harness
        .core
        .tend_waking(Arc::clone(&engine) as _, false, "Oui ?")
        .await;

    // Assert
    assert_eq!(state.expect("passage réussi"), None);
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_refuse_call_when_voice_disabled() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let result = harness.core.set_wake_enabled(pin(), true).await;

    // Assert
    assert!(matches!(result, Err(SessionError::VoiceDisabled)));
}

#[tokio::test]
async fn should_refuse_call_when_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .set_voice_enabled(pin(), true)
        .await
        .expect("voix");

    // Act
    let wrong = Some("0000".to_owned().into());
    let result = harness.core.set_wake_enabled(wrong, true).await;

    // Assert
    assert!(matches!(result, Err(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_keep_microphone_closed_when_no_interface_shows_it() {
    // Arrange
    let awake = listening().await;

    // Act
    awake.harness.core.unwatch_voice().await.expect("oubliée");
    awake.tend().await;

    // Assert
    assert_eq!(awake.microphones(), 0);
}

#[tokio::test]
async fn should_send_request_once_and_close_microphone_when_called() {
    // Arrange
    let awake = listening().await;

    // Act
    awake.hear(request());
    awake.tend().await;

    // Assert
    assert_eq!(awake.microphones(), 0);
    assert_eq!(
        seen(&awake.received)[1..],
        [
            json!({ "kind": "waking", "state": "off" }),
            json!({ "kind": "heard", "text": "quelle heure est-il ?", "cutShort": false }),
        ]
    );
}

#[tokio::test]
async fn should_answer_then_accept_any_sentence_when_only_name_is_said() {
    // Arrange
    let awake = listening().await;

    // Act
    awake.hear(WakeCall::Name);
    let during = (awake.tend().await, awake.microphones());
    awake.engine.speech.end(Ok(()));
    tokio::time::sleep(Duration::from_millis(550)).await;
    let after = awake.tend().await;

    // Assert
    assert_eq!(during, (Some(WakeStateDto::Off), 0));
    assert_eq!(
        awake.engine.speech.said(),
        ["voix 9", "Oui ?", "fini", "tu"]
    );
    assert_eq!(after, Some(WakeStateDto::Attentive));
    assert_eq!(awake.engine.wake.opened(), [false, true]);
}

#[tokio::test]
async fn should_require_name_again_when_nobody_spoke_after_it() {
    // Arrange
    let awake = awake_with(FakeEngine {
        can_speak: false,
        ..engine()
    })
    .await;
    awake.tend().await;
    awake.hear(WakeCall::Name);
    tokio::time::sleep(Duration::from_millis(550)).await;
    awake.tend().await;

    // Act
    awake.hear(WakeCall::Silence);
    awake.tend().await;

    // Assert
    assert_eq!(awake.engine.wake.opened(), [false, true, false]);
}

#[tokio::test]
async fn should_close_microphone_when_windows_is_locked() {
    // Arrange
    let awake = listening().await;

    // Act
    let state = awake.tend_while(true).await;

    // Assert
    assert_eq!((state, awake.microphones()), (Some(WakeStateDto::Off), 0));
}

#[tokio::test]
async fn should_close_microphone_when_profile_locked() {
    // Arrange
    let awake = listening().await;

    // Act
    awake.harness.core.lock_profile().await.expect("verrouillé");

    // Assert
    assert_eq!((awake.tend().await, awake.microphones()), (None, 0));
}

#[tokio::test]
async fn should_stay_closed_until_resumed_when_emergency_stop_pressed() {
    // Arrange
    let awake = listening().await;
    awake.harness.core.emergency_stop().await.expect("arrêt");
    let stopped = (awake.tend().await, awake.microphones());

    // Act
    awake
        .harness
        .core
        .pause_waking(false)
        .await
        .expect("repris");
    let resumed = awake.tend().await;

    // Assert
    assert_eq!(stopped, (Some(WakeStateDto::Paused), 0));
    assert_eq!(resumed, Some(WakeStateDto::Listening));
}

#[tokio::test]
async fn should_leave_microphone_to_button_when_user_holds_it() {
    // Arrange
    let awake = listening().await;
    let engine = Arc::clone(&awake.engine);

    // Act
    awake
        .harness
        .core
        .start_listening(engine)
        .await
        .expect("écoute au bouton");
    let state = awake.tend().await;

    // Assert
    assert_eq!((state, awake.microphones()), (Some(WakeStateDto::Off), 1));
}

#[tokio::test]
async fn should_not_hear_itself_when_speaking() {
    // Arrange
    let awake = listening().await;
    let engine = Arc::clone(&awake.engine);

    // Act
    let preview = awake.harness.core.preview_voice(engine, 3, "Bonjour.");
    preview.await.expect("aperçu");

    // Assert
    assert_eq!(awake.microphones(), 0);
    assert_eq!(awake.tend().await, Some(WakeStateDto::Off));
}

#[tokio::test]
async fn should_forget_request_when_paused_before_it_is_written() {
    // Arrange
    let awake = listening().await;
    awake
        .harness
        .core
        .pause_waking(true)
        .await
        .expect("suspendu");

    // Act
    awake.hear(request());

    // Assert
    assert_eq!(
        seen(&awake.received).last(),
        Some(&json!({ "kind": "waking", "state": "paused" }))
    );
}

#[tokio::test]
async fn should_report_microphone_failure_once_when_it_cannot_open() {
    // Arrange
    let awake = awake_with(FakeEngine {
        microphone: Err(VoiceError::Microphone),
        ..engine()
    })
    .await;

    // Act
    awake.tend().await;
    awake.tend().await;

    // Assert
    assert_eq!(
        seen(&awake.received),
        [json!({ "kind": "failed", "code": "MICROPHONE_UNAVAILABLE" })]
    );
}

/// « Nexus » vient d'être dit seul, sans réponse parlée.
async fn called() -> Awake {
    let awake = awake_with(FakeEngine {
        can_speak: false,
        ..engine()
    })
    .await;
    awake.tend().await;
    awake.hear(WakeCall::Name);
    awake
}

#[tokio::test]
async fn should_require_name_when_windows_was_locked_after_it() {
    // Arrange
    let awake = called().await;

    // Act
    awake.tend_while(true).await;
    tokio::time::sleep(Duration::from_millis(550)).await;
    let state = awake.tend().await;

    // Assert
    assert_eq!(state, Some(WakeStateDto::Listening));
}

#[tokio::test]
async fn should_require_name_when_button_was_used_after_it() {
    // Arrange
    let awake = called().await;
    let core = &awake.harness.core;
    let engine = Arc::clone(&awake.engine);
    core.start_listening(engine)
        .await
        .expect("écoute au bouton");
    core.cancel_listening().await.expect("annulée");

    // Act
    tokio::time::sleep(Duration::from_millis(550)).await;
    let state = awake.tend().await;

    // Assert
    assert_eq!(state, Some(WakeStateDto::Listening));
}

#[tokio::test]
async fn should_wait_silently_when_detector_is_missing() {
    // Arrange
    let awake = awake_with(FakeEngine {
        can_wake: false,
        ..engine()
    })
    .await;

    // Act
    let state = awake.tend().await;

    // Assert
    assert_eq!((state, awake.microphones()), (Some(WakeStateDto::Off), 0));
    assert!(seen(&awake.received).is_empty());
}

#[tokio::test]
async fn should_report_failure_once_when_microphone_opens_then_fails_twice() {
    // Arrange
    let awake = listening().await;
    awake.engine.wake.end(Err(VoiceError::Microphone));
    awake
        .harness
        .core
        .pause_waking(false)
        .await
        .expect("repris");
    awake.tend().await;

    // Act
    awake.engine.wake.end(Err(VoiceError::Microphone));

    // Assert
    let failures = seen(&awake.received)
        .into_iter()
        .filter(|event| event["kind"] == "failed");
    assert_eq!(failures.count(), 1);
}

#[tokio::test]
async fn should_keep_call_off_when_voice_is_turned_on_again() {
    // Arrange
    let awake = listening().await;
    let core = &awake.harness.core;
    core.set_voice_enabled(pin(), false).await.expect("coupée");

    // Act
    core.set_voice_enabled(pin(), true).await.expect("activée");

    // Assert
    assert_eq!((awake.tend().await, awake.microphones()), (None, 0));
}

#[tokio::test]
async fn should_close_microphone_when_voice_is_turned_off() {
    // Arrange
    let awake = listening().await;

    // Act
    awake
        .harness
        .core
        .set_voice_enabled(pin(), false)
        .await
        .expect("voix coupée");
    awake.tend().await;

    // Assert
    assert_eq!(awake.microphones(), 0);
}
