//! Tests de l'ouverture d'une adresse trouvée sur le web.

use std::sync::{Arc, Mutex};

use crate::error::SessionError;
use crate::links::{LinkError, LinkOpener};
use crate::test_support::{Harness, harness, recording_sink, reply, unlocked_harness};

const URL: &str = "https://example.com/a";

struct FakeBrowser {
    answer: Result<(), LinkError>,
    opened: Mutex<Vec<String>>,
}

impl FakeBrowser {
    fn answering(answer: Result<(), LinkError>) -> Arc<Self> {
        let opened = Mutex::new(Vec::new());
        Arc::new(Self { answer, opened })
    }

    fn opened(&self) -> Vec<String> {
        self.opened.lock().expect("verrou libre").clone()
    }
}

impl LinkOpener for FakeBrowser {
    fn open(&self, url: &str) -> Result<(), LinkError> {
        let mut opened = self.opened.lock().expect("verrou libre");
        opened.push(url.to_owned());
        self.answer
    }
}

/// Session dont la conversation a trouvé [`URL`].
async fn harness_with_source() -> Harness {
    let harness = unlocked_harness().await;
    harness.mock.push_message_stream(reply("Bonjour"));
    let (sink, _received) = recording_sink();
    let sent = harness.core.send_message("Bonjour", sink).await;
    sent.expect("tour terminé");
    let session = harness.core.active().await.expect("session ouverte");
    let mut store = session.store.lock().expect("verrou libre");
    let recorded = store.record_web_sources([URL], jiff::Timestamp::UNIX_EPOCH);
    recorded.expect("adresse gardée");
    drop(store);
    harness
}

#[tokio::test]
async fn should_open_address_when_search_found_it() {
    // Arrange
    let harness = harness_with_source().await;
    let browser = FakeBrowser::answering(Ok(()));

    // Act
    let opened = harness
        .core
        .open_link(browser.clone(), URL.to_owned())
        .await;

    // Assert
    opened.expect("adresse ouverte");
    assert_eq!(browser.opened(), [URL]);
}

#[tokio::test]
async fn should_not_open_address_when_no_search_found_it() {
    // Arrange
    let harness = harness_with_source().await;
    let browser = FakeBrowser::answering(Ok(()));

    // Act
    let other = format!("{URL}?secret=1234");
    let opened = harness.core.open_link(browser.clone(), other).await;

    // Assert
    assert!(matches!(opened, Err(SessionError::UnknownLink)));
    assert!(browser.opened().is_empty());
}

#[tokio::test]
async fn should_report_failure_when_system_refuses_address() {
    // Arrange
    let harness = harness_with_source().await;
    let browser = FakeBrowser::answering(Err(LinkError));

    // Act
    let opened = harness.core.open_link(browser, URL.to_owned()).await;

    // Assert
    assert!(matches!(opened, Err(SessionError::Link(LinkError))));
}

#[tokio::test]
async fn should_refuse_address_when_no_profile_is_open() {
    // Arrange
    let harness = harness();
    let browser = FakeBrowser::answering(Ok(()));

    // Act
    let opened = harness.core.open_link(browser, URL.to_owned()).await;

    // Assert
    assert!(matches!(opened, Err(SessionError::NoActiveProfile)));
}
