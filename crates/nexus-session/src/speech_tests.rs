//! Tests de la lecture des réponses, avec un haut-parleur simulé.

use std::sync::{Arc, Mutex};

use nexus_agent::test_util::ErrorType;
use serde_json::{Value, json};

use crate::SessionError;
use crate::ipc::TurnOutcomeDto;
use crate::test_support::{Harness, pin, reply, unlocked_harness};
use crate::voice::VoiceError;
use crate::voice_fakes::{FakeEngine, FakeSpeech, engine, recording, seen};

/// Profil ouvert, voix activée, interface branchée.
struct Voiced {
    harness: Harness,
    received: Arc<Mutex<Vec<Value>>>,
    engine: Arc<FakeEngine>,
    speech: Arc<FakeSpeech>,
}

async fn voiced_with(engine: FakeEngine) -> Voiced {
    let harness = unlocked_harness().await;
    harness
        .core
        .set_voice_enabled(pin(), true)
        .await
        .expect("voix activée");
    let (sink, received) = recording();
    harness.core.watch_voice(sink).await.expect("branchée");
    let speech = Arc::clone(&engine.speech);
    Voiced {
        harness,
        received,
        engine: Arc::new(engine),
        speech,
    }
}

async fn voiced() -> Voiced {
    voiced_with(engine()).await
}

impl Voiced {
    /// Aperçu en cours : une lecture que rien d'autre ne termine.
    async fn speaking() -> Self {
        let voiced = voiced().await;
        voiced.preview(3).await.expect("aperçu");
        voiced
    }

    async fn preview(&self, voice: u8) -> Result<(), SessionError> {
        let engine = Arc::clone(&self.engine);
        self.harness
            .core
            .preview_voice(engine, voice, "Bonjour.")
            .await
    }

    /// Envoie un message dicté, dont la réponse est `answer`.
    async fn dictate(&self, answer: &str) {
        self.harness.mock.push_message_stream(reply(answer));
        self.send().await.expect("réponse reçue");
    }

    async fn send(&self) -> Result<TurnOutcomeDto, SessionError> {
        let engine = Arc::clone(&self.engine);
        self.harness
            .core
            .send_dictated_message("bonjour", engine, Arc::new(|_| {}))
            .await
    }

    /// Textes confiés à la voix, sans leur découpage par le réseau.
    fn said(&self) -> String {
        self.speech.said().join("|")
    }

    fn last_event(&self) -> Option<Value> {
        seen(&self.received).last().cloned()
    }
}

#[tokio::test]
async fn should_read_answer_with_chosen_voice_when_message_dictated() {
    // Arrange
    let voiced = voiced().await;
    voiced
        .harness
        .core
        .set_speech(true, 4)
        .await
        .expect("réglée");

    // Act
    voiced.dictate("Bonjour").await;

    // Assert
    assert_eq!(voiced.said(), "voix 4|Bonjour|fini");
    assert_eq!(
        voiced.last_event(),
        Some(json!({ "kind": "speaking", "active": true }))
    );
}

#[tokio::test]
async fn should_stay_silent_when_message_written() {
    // Arrange
    let voiced = voiced().await;
    voiced.harness.mock.push_message_stream(reply("Bonjour"));

    // Act
    let sent = voiced
        .harness
        .core
        .send_message("bonjour", Arc::new(|_| {}))
        .await;

    // Assert
    assert!(sent.is_ok());
    assert_eq!(voiced.said(), "");
}

#[tokio::test]
async fn should_stay_silent_when_profile_does_not_want_reading() {
    // Arrange
    let voiced = voiced().await;
    voiced
        .harness
        .core
        .set_speech(false, 9)
        .await
        .expect("réglée");

    // Act
    voiced.dictate("Bonjour").await;

    // Assert
    assert_eq!(voiced.said(), "");
}

#[tokio::test]
async fn should_answer_without_reading_when_speech_models_missing() {
    // Arrange
    let voiced = voiced_with(FakeEngine {
        can_speak: false,
        ..engine()
    })
    .await;

    // Act
    voiced.dictate("Bonjour").await;

    // Assert
    assert_eq!(voiced.said(), "");
}

#[tokio::test]
async fn should_stop_reading_when_answer_fails() {
    // Arrange
    let voiced = voiced().await;
    voiced
        .harness
        .mock
        .push_api_error(400, ErrorType::InvalidRequest, "refus");

    // Act
    let sent = voiced.send().await;

    // Assert
    assert!(sent.is_err());
    assert_eq!(voiced.said(), "voix 9|tu");
}

#[tokio::test]
async fn should_say_reading_is_over_when_last_sentence_played() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.speech.end(Ok(()));

    // Assert
    assert_eq!(voiced.said(), "voix 3|Bonjour.|fini|tu");
    assert_eq!(
        voiced.last_event(),
        Some(json!({ "kind": "speaking", "active": false }))
    );
}

#[tokio::test]
async fn should_tell_interface_when_loudspeaker_fails() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.speech.end(Err(VoiceError::Loudspeaker));

    // Assert
    assert_eq!(
        voiced.last_event(),
        Some(json!({ "kind": "speechFailed", "code": "LOUDSPEAKER_UNAVAILABLE" }))
    );
}

#[tokio::test]
async fn should_be_silent_when_user_asks() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.harness.core.stop_speaking().await.expect("tu");

    // Assert
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_be_silent_when_user_speaks() {
    // Arrange
    let voiced = Voiced::speaking().await;
    let engine = Arc::clone(&voiced.engine);

    // Act
    let started = voiced.harness.core.start_listening(engine).await;

    // Assert
    assert!(started.expect("micro ouvert").is_some());
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_not_speak_when_microphone_already_open() {
    // Arrange
    let voiced = voiced().await;
    let engine = Arc::clone(&voiced.engine);
    let core = &voiced.harness.core;
    core.start_listening(engine).await.expect("micro ouvert");

    // Act
    voiced.dictate("Bonjour").await;

    // Assert
    assert_eq!(voiced.said(), "voix 9|tu");
}

#[tokio::test]
async fn should_be_silent_when_profile_locked() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced
        .harness
        .core
        .lock_profile()
        .await
        .expect("verrouillé");

    // Assert
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_be_silent_when_new_conversation_starts() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    let started = voiced.harness.core.new_conversation().await;

    // Assert
    assert!(started.is_ok());
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_be_silent_when_emergency_stop() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.harness.core.emergency_stop().await.expect("arrêté");

    // Assert
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_be_silent_when_voice_disabled() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced
        .harness
        .core
        .set_voice_enabled(pin(), false)
        .await
        .expect("voix coupée");

    // Assert
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_be_silent_when_page_reloads() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.harness.core.unwatch_voice().await.expect("oubliée");

    // Assert
    assert!(voiced.said().ends_with("|tu"));
}

#[tokio::test]
async fn should_replace_preview_when_another_voice_chosen() {
    // Arrange
    let voiced = Voiced::speaking().await;

    // Act
    voiced.preview(5).await.expect("aperçu");

    // Assert
    assert_eq!(
        voiced.said(),
        "voix 3|Bonjour.|fini|tu|voix 5|Bonjour.|fini"
    );
}

#[tokio::test]
async fn should_refuse_preview_when_speech_models_missing() {
    // Arrange
    let voiced = voiced_with(FakeEngine {
        can_speak: false,
        ..engine()
    })
    .await;

    // Act
    let previewed = voiced.preview(3).await;

    // Assert
    assert!(matches!(previewed, Err(SessionError::VoiceNotInstalled)));
}

#[tokio::test]
async fn should_refuse_voice_when_it_does_not_exist() {
    // Arrange
    let voiced = voiced().await;

    // Act
    let chosen = voiced.harness.core.set_speech(true, 10).await;

    // Assert
    assert!(matches!(chosen, Err(SessionError::UnknownVoice)));
}

#[tokio::test]
async fn should_remember_voice_when_profile_opened_again() {
    // Arrange
    let voiced = voiced().await;
    let core = &voiced.harness.core;
    core.set_speech(false, 2).await.expect("réglée");
    core.lock_profile().await.expect("verrouillé");
    core.unlock_profile("melvyn", pin()).await.expect("ouvert");

    // Act
    let status = core
        .voice_status(Arc::clone(&voiced.engine) as _, true)
        .await;

    // Assert
    let speech = status.expect("état lu").speech;
    assert_eq!((speech.enabled, speech.voice), (false, 2));
}

#[tokio::test]
async fn should_not_begin_when_silence_asked_during_preparation() {
    // Arrange
    let voiced = voiced().await;
    let speech = Arc::clone(&voiced.harness.core.active().await.expect("session").speech);
    let cancels = speech.cancels().expect("lu");
    voiced.harness.core.stop_speaking().await.expect("tu");

    // Act
    let begun = speech.begin(voiced.engine.as_ref(), 3, cancels);

    // Assert
    assert!(matches!(begun, Ok(None)));
    assert_eq!(voiced.said(), "");
}

#[tokio::test]
async fn should_refuse_message_when_its_profile_was_locked_before_sending() {
    // Arrange
    let voiced = voiced().await;
    let core = &voiced.harness.core;
    let session = core.active().await.expect("session");
    core.lock_profile().await.expect("verrouillé");
    core.unlock_profile("melvyn", pin()).await.expect("ouvert");

    // Act
    let sent = core
        .run_message(&session, "bonjour", Arc::new(|_| {}))
        .await;

    // Assert
    assert!(sent.is_err());
    assert!(voiced.harness.mock.requests().is_empty());
}
