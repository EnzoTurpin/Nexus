//! Tests de la voix, avec un micro et des modèles simulés.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::test_support::{Harness, pin, unlocked_harness};
use crate::voice::{VoiceEngine, VoiceError};
use crate::voice_fakes::{FakeEngine, engine, recording, seen};
use crate::{AppCore, SessionError};

async fn enable(core: &AppCore) {
    core.set_voice_enabled(pin(), true)
        .await
        .expect("voix activée");
}

/// Profil ouvert, voix activée et interface branchée.
async fn voiced() -> (Harness, Arc<Mutex<Vec<Value>>>) {
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    let (sink, received) = recording();
    harness.core.watch_voice(sink).await.expect("branchée");
    (harness, received)
}

#[tokio::test]
async fn should_send_heard_text_when_key_released() {
    // Arrange
    let (harness, received) = voiced().await;
    let started = harness.core.start_listening(Arc::new(engine())).await;

    // Act
    harness.core.finish_listening(None).await.expect("fini");

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert_eq!(
        seen(&received),
        [
            json!({ "kind": "opening" }),
            json!({ "kind": "listening" }),
            json!({ "kind": "writing" }),
            json!({ "kind": "heard", "text": "quelle heure est-il ?", "cutShort": false }),
        ]
    );
}

#[tokio::test]
async fn should_say_nothing_heard_when_text_blank() {
    // Arrange
    let (harness, received) = voiced().await;
    let silent = FakeEngine {
        heard: Ok(" "),
        ..engine()
    };
    let started = harness.core.start_listening(Arc::new(silent)).await;

    // Act
    harness.core.finish_listening(None).await.expect("fini");

    // Assert
    assert!(started.is_ok());
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "stopped", "reason": "nothingHeard" }))
    );
}

#[tokio::test]
async fn should_keep_microphone_closed_when_voice_disabled() {
    // Arrange
    let harness = unlocked_harness().await;
    let (sink, received) = recording();
    harness.core.watch_voice(sink).await.expect("branchée");
    let engine = Arc::new(engine());
    let open = Arc::clone(&engine.open);

    // Act
    let started = harness.core.start_listening(engine).await;

    // Assert
    assert_eq!(started.expect("refusé sans erreur"), None);
    assert_eq!(open.load(Ordering::SeqCst), 0);
    assert_eq!(
        seen(&received),
        [json!({ "kind": "failed", "code": "VOICE_DISABLED" })]
    );
}

#[tokio::test]
async fn should_keep_microphone_closed_when_nothing_shows_it() {
    // Arrange
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    let engine = Arc::new(engine());
    let open = Arc::clone(&engine.open);

    // Act
    let started = harness.core.start_listening(engine).await;

    // Assert
    assert_eq!(started.expect("refusé sans erreur"), None);
    assert_eq!(open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_ask_for_models_when_not_installed() {
    // Arrange
    let (harness, received) = voiced().await;
    let missing = FakeEngine {
        installed: AtomicBool::new(false),
        ..engine()
    };

    // Act
    let started = harness.core.start_listening(Arc::new(missing)).await;

    // Assert
    assert_eq!(started.expect("refusé sans erreur"), None);
    assert_eq!(
        seen(&received),
        [json!({ "kind": "failed", "code": "VOICE_NOT_INSTALLED" })]
    );
}

#[tokio::test]
async fn should_report_microphone_when_it_does_not_open() {
    // Arrange
    let (harness, received) = voiced().await;
    let denied = FakeEngine {
        microphone: Err(VoiceError::MicrophoneDenied),
        ..engine()
    };

    // Act
    let started = harness.core.start_listening(Arc::new(denied)).await;

    // Assert
    assert_eq!(started.expect("échec transmis"), None);
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "failed", "code": "MICROPHONE_DENIED" }))
    );
}

#[tokio::test]
async fn should_open_one_microphone_when_started_twice() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine: Arc<FakeEngine> = Arc::new(engine());
    let first = harness.core.start_listening(engine.clone()).await;

    // Act
    let second = harness.core.start_listening(engine.clone()).await;

    // Assert
    assert!(first.expect("micro ouvert").is_some());
    assert_eq!(second.expect("ignoré"), None);
    assert_eq!(engine.open.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn should_close_microphone_when_profile_locked() {
    // Arrange
    let (harness, received) = voiced().await;
    let engine = Arc::new(engine());
    let started = harness.core.start_listening(engine.clone()).await;

    // Act
    harness.core.lock_profile().await.expect("verrouillé");

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "stopped", "reason": "cancelled" }))
    );
}

#[tokio::test]
async fn should_close_microphone_when_emergency_stop() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine = Arc::new(engine());
    let started = harness.core.start_listening(engine.clone()).await;

    // Act
    harness.core.emergency_stop().await.expect("arrêt traité");

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_close_microphone_when_voice_turned_off() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine = Arc::new(engine());
    let started = harness.core.start_listening(engine.clone()).await;

    // Act
    harness
        .core
        .set_voice_enabled(pin(), false)
        .await
        .expect("voix coupée");

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_discard_microphone_when_released_while_opening() {
    // Arrange
    let (harness, received) = voiced().await;
    let session = harness.core.active().await.expect("session");
    let cancels = session.listening.cancels().expect("lu");
    let id = session
        .listening
        .begin(cancels)
        .expect("lu")
        .expect("réservée");
    harness.core.finish_listening(None).await.expect("relâché");
    let engine = engine();

    // Act
    let opened = session
        .listening
        .opened(id, engine.listen().expect("micro ouvert"));

    // Assert
    assert!(!opened.expect("traité"));
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "stopped", "reason": "tooShort" }))
    );
}

#[tokio::test]
async fn should_drop_text_when_cancelled_while_writing() {
    // Arrange
    let (harness, received) = voiced().await;
    let started = harness.core.start_listening(Arc::new(engine())).await;
    let session = harness.core.active().await.expect("session");
    let (id, _listening) = session.listening.release(None).expect("lu").expect("fini");
    harness.core.cancel_listening().await.expect("annulée");

    // Act
    let heard = crate::ipc::VoiceEventDto::Heard {
        text: "trop tard".to_owned(),
        cut_short: false,
    };
    session.listening.end(id, heard).expect("ignoré");

    // Assert
    assert!(started.is_ok());
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "stopped", "reason": "cancelled" }))
    );
}

#[tokio::test]
async fn should_keep_listening_when_older_time_limit_ends() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine = Arc::new(engine());
    let started = harness.core.start_listening(engine.clone()).await;
    let id = started.expect("micro ouvert").expect("numéro");

    // Act
    harness
        .core
        .finish_listening(Some(id - 1))
        .await
        .expect("ignoré");

    // Assert
    assert_eq!(engine.open.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn should_keep_listening_when_time_limit_of_previous_session_ends() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine = Arc::new(engine());
    let first = harness.core.start_listening(engine.clone()).await;
    harness.core.lock_profile().await.expect("verrouillé");
    harness
        .core
        .unlock_profile("melvyn", pin())
        .await
        .expect("déverrouillé");
    let (sink, _received) = recording();
    harness.core.watch_voice(sink).await.expect("branchée");
    let second = harness.core.start_listening(engine.clone()).await;

    // Act
    let old = first.expect("micro ouvert");
    harness.core.finish_listening(old).await.expect("ignoré");

    // Assert
    assert!(old.is_some() && second.expect("micro ouvert").is_some());
    assert_eq!(engine.open.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn should_mark_text_as_cut_short_when_time_limit_reached() {
    // Arrange
    let (harness, received) = voiced().await;
    let started = harness.core.start_listening(Arc::new(engine())).await;
    let id = started.expect("micro ouvert").expect("numéro");

    // Act
    harness.core.expire_listening(id).await.expect("fini");

    // Assert
    assert_eq!(
        seen(&received).last(),
        Some(&json!({ "kind": "heard", "text": "quelle heure est-il ?", "cutShort": true }))
    );
}

#[tokio::test]
async fn should_close_microphone_when_another_page_watches() {
    // Arrange
    let (harness, _received) = voiced().await;
    let engine = Arc::new(engine());
    let started = harness.core.start_listening(engine.clone()).await;
    let (sink, _after_reload) = recording();

    // Act
    harness.core.watch_voice(sink).await.expect("branchée");

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_keep_microphone_closed_when_page_is_gone() {
    // Arrange
    let (harness, _received) = voiced().await;
    harness.core.unwatch_voice().await.expect("page oubliée");
    let engine = Arc::new(engine());

    // Act
    let started = harness.core.start_listening(engine.clone()).await;

    // Assert
    assert_eq!(started.expect("ignoré"), None);
    assert_eq!(engine.open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn should_not_begin_when_cancelled_since_the_request() {
    // Arrange
    let (harness, _received) = voiced().await;
    let session = harness.core.active().await.expect("session");
    let requested = session.listening.cancels().expect("lu");
    harness.core.emergency_stop().await.expect("arrêt traité");

    // Act
    let begun = session.listening.begin(requested);

    // Assert
    assert_eq!(begun.expect("traité"), None);
}

#[tokio::test]
async fn should_refuse_voice_when_pin_wrong() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let enabled = harness
        .core
        .set_voice_enabled(Some("0000".to_owned().into()), true)
        .await;

    // Assert
    assert!(matches!(enabled, Err(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_remember_voice_when_profile_unlocked_again() {
    // Arrange
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    harness.core.lock_profile().await.expect("verrouillé");

    // Act
    harness
        .core
        .unlock_profile("melvyn", pin())
        .await
        .expect("déverrouillé");

    // Assert
    let ready = harness.core.voice_ready(Arc::new(engine())).await;
    assert!(ready.expect("état lu"));
}

#[tokio::test]
async fn should_not_be_ready_when_profile_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    harness.core.lock_profile().await.expect("verrouillé");

    // Act
    let ready = harness.core.voice_ready(Arc::new(engine())).await;

    // Assert
    assert!(!ready.expect("état lu"));
}

#[tokio::test]
async fn should_refuse_download_when_voice_disabled() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let installed = harness.core.install_voice(Arc::new(engine())).await;

    // Assert
    assert!(matches!(installed, Err(SessionError::VoiceDisabled)));
}

#[tokio::test]
async fn should_show_models_when_downloaded() {
    // Arrange
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    let missing = FakeEngine {
        installed: AtomicBool::new(false),
        ..engine()
    };
    let engine: Arc<dyn VoiceEngine> = Arc::new(missing);

    // Act
    let installed = harness.core.install_voice(Arc::clone(&engine)).await;

    // Assert
    let status = harness.core.voice_status(engine, true).await.expect("état");
    assert!(installed.is_ok());
    assert_eq!(
        serde_json::to_value(status).expect("état sérialisé"),
        json!({
            "enabled": true, "installed": true, "shortcut": true, "totalBytes": 100,
            "missingBytes": 0, "speech": { "enabled": true, "voice": 9, "installed": true },
            "wake": { "enabled": false, "installed": true },
            "receivedBytes": null, "failure": null
        })
    );
}

#[tokio::test]
async fn should_keep_failure_when_download_fails() {
    // Arrange
    let harness = unlocked_harness().await;
    enable(&harness.core).await;
    let offline: Arc<dyn VoiceEngine> = Arc::new(FakeEngine {
        installed: AtomicBool::new(false),
        install: Err(VoiceError::Download),
        ..engine()
    });

    // Act
    let installed = harness.core.install_voice(Arc::clone(&offline)).await;

    // Assert
    let status = harness.core.voice_status(offline, false).await;
    let sent = serde_json::to_value(status.expect("état")).expect("état sérialisé");
    assert!(matches!(
        installed,
        Err(SessionError::Voice(VoiceError::Download))
    ));
    assert_eq!(sent["failure"], "VOICE_DOWNLOAD_FAILED");
}
