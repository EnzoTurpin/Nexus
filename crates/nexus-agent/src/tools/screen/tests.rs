//! Tests du regard sur l'écran, avec une fausse image et de fausses réponses de l'API.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{BillingMonth, MicroUsd};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::screen::Screenshot;
use crate::settings::TurnSettings;
use crate::test_support::{now, open_conversation, reply, tool_context_with};

/// Écran d'un point, qui compte les captures.
pub(crate) struct FakeScreen {
    error: Option<CaptureError>,
    captures: AtomicUsize,
    /// Annulé pendant la capture.
    stop: Option<CancellationToken>,
}

impl FakeScreen {
    pub(crate) fn showing() -> Arc<Self> {
        Arc::new(Self::new(None, None))
    }

    pub(crate) fn failing(error: CaptureError) -> Arc<Self> {
        Arc::new(Self::new(Some(error), None))
    }

    const fn new(error: Option<CaptureError>, stop: Option<CancellationToken>) -> Self {
        Self {
            error,
            captures: AtomicUsize::new(0),
            stop,
        }
    }

    pub(crate) fn captures(&self) -> usize {
        self.captures.load(Ordering::SeqCst)
    }
}

impl ScreenCapturer for FakeScreen {
    fn capture(&self) -> Result<Screenshot, CaptureError> {
        self.captures.fetch_add(1, Ordering::SeqCst);
        if let Some(stop) = &self.stop {
            stop.cancel();
        }
        self.error.map_or_else(
            || {
                Ok(Screenshot {
                    width: 1,
                    height: 1,
                    rgb: vec![255, 0, 0],
                })
            },
            Err,
        )
    }
}

fn setup(mock: &MockHttpClient) -> (ToolContext, Arc<Mutex<ProfileStore>>) {
    let mut store = ProfileStore::open_in_memory().expect("base ouverte");
    open_conversation(&mut store);
    let store = Arc::new(Mutex::new(store));
    (tool_context_with(&store, mock), store)
}

fn answering(text: &str, stop_reason: &str) -> MockHttpClient {
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply(text, stop_reason));
    mock
}

async fn look(
    screen: &Arc<FakeScreen>,
    context: &ToolContext,
    store: &Mutex<ProfileStore>,
) -> Result<Value, ToolError> {
    let screen: Arc<dyn ScreenCapturer> = Arc::<FakeScreen>::clone(screen);
    let tool = LookAtScreen { screen };
    let mut call = tool.prepare(&json!({ "question": "Quelle erreur ?" }))?;
    call.check(context).await?;
    call.gather(context).await?;
    let text = call.execute(&mut store.lock().expect("verrou libre"), now())?;
    Ok(serde_json::from_str(&text).expect("JSON"))
}

#[tokio::test]
async fn should_return_description_as_data_when_screen_is_read() {
    // Arrange
    let (context, store) = setup(&answering("Erreur 0x80070005.", "end_turn"));

    // Act
    let seen = look(&FakeScreen::showing(), &context, &store).await;

    // Assert
    let seen = seen.expect("écran lu");
    assert_eq!(seen["ecran"], "Erreur 0x80070005.");
    assert_eq!(seen["note"], UNTRUSTED);
}

#[tokio::test]
async fn should_send_only_image_and_question_when_looking() {
    // Arrange
    let mock = answering("Une erreur.", "end_turn");
    let (context, store) = setup(&mock);

    // Act
    look(&FakeScreen::showing(), &context, &store)
        .await
        .expect("écran lu");

    // Assert
    let request = mock.requests()[0].json();
    let messages = request["messages"].as_array().expect("messages");
    let content = messages[0]["content"].as_array().expect("contenu");
    assert_eq!((messages.len(), content.len()), (1, 2));
    assert_eq!(content[0]["source"]["media_type"], "image/png");
    assert_eq!(content[1]["text"], "Quelle erreur ?");
}

#[tokio::test]
async fn should_count_cost_in_budget_when_screen_is_read() {
    // Arrange
    let (context, store) = setup(&answering("Une erreur.", "end_turn"));

    // Act
    look(&FakeScreen::showing(), &context, &store)
        .await
        .expect("écran lu");

    // Assert : 1 000 jetons lus et 100 écrits par Opus 5.5.
    let store = store.lock().expect("verrou libre");
    let spend = store.monthly_spend(BillingMonth::containing(now()));
    assert_eq!(spend.expect("dépense lue"), MicroUsd::from_micros(6_000));
}

#[tokio::test]
async fn should_not_capture_when_budget_is_exhausted() {
    // Arrange
    let mock = MockHttpClient::new();
    let (mut context, store) = setup(&mock);
    context.side.monthly_budget = Some(MicroUsd::from_micros(0));
    let screen = FakeScreen::showing();

    // Act
    let seen = look(&screen, &context, &store).await;

    // Assert
    assert!(matches!(seen, Err(ToolError::Refused(_))));
    assert_eq!((screen.captures(), mock.requests().len()), (0, 0));
}

#[tokio::test]
async fn should_send_nothing_when_windows_is_locked() {
    // Arrange
    let mock = MockHttpClient::new();
    let (context, store) = setup(&mock);

    // Act
    let seen = look(&FakeScreen::failing(CaptureError::Away), &context, &store).await;

    // Assert
    assert!(matches!(seen, Err(ToolError::Refused(AWAY))));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_send_nothing_when_emergency_stop_came_during_capture() {
    // Arrange
    let mock = MockHttpClient::new();
    let (context, store) = setup(&mock);
    let screen = Arc::new(FakeScreen::new(None, Some(context.side.cancel.clone())));

    // Act
    let seen = look(&screen, &context, &store).await;

    // Assert
    assert!(matches!(seen, Err(ToolError::Cancelled)));
    assert_eq!((screen.captures(), mock.requests().len()), (1, 0));
}

#[tokio::test]
async fn should_send_nothing_when_capability_was_withdrawn_during_capture() {
    // Arrange
    let mock = MockHttpClient::new();
    let (mut context, store) = setup(&mock);
    let (_sender, receiver) = tokio::sync::watch::channel(TurnSettings::closed());
    context.settings = receiver;

    // Act
    let seen = look(&FakeScreen::showing(), &context, &store).await;

    // Assert
    assert!(matches!(seen, Err(ToolError::Cancelled)));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_fail_when_model_refuses_to_answer() {
    // Arrange
    let (context, store) = setup(&answering("Non.", "refusal"));

    // Act
    let seen = look(&FakeScreen::showing(), &context, &store).await;

    // Assert
    assert!(matches!(
        seen,
        Err(ToolError::Failed(AgentError::InvalidResponse))
    ));
}
