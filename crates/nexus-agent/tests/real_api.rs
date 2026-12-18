//! Tour réel contre l'API Claude, lancé à la main parce qu'il coûte quelques centimes :
//!
//! ```text
//! cargo test -p nexus-agent --test real_api -- --ignored
//! ```
//!
//! La clé est lue dans `ANTHROPIC_API_KEY` (voir `.env.example`).

#[cfg(test)]
mod support {
    use std::sync::{Arc, Mutex};

    use nexus_agent::{Agent, SecretString};
    use nexus_core::SystemClock;
    use nexus_storage::ProfileStore;

    pub fn agent() -> Agent {
        // Pas d'`expect` sur le résultat : son message afficherait une clé qui n'est pas en UTF-8.
        let Ok(key) = std::env::var("ANTHROPIC_API_KEY") else {
            panic!("ANTHROPIC_API_KEY absente ou illisible");
        };
        let store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        Agent::new(
            &SecretString::from(key),
            Arc::new(Mutex::new(store)),
            Arc::new(SystemClock),
        )
        .expect("agent construit")
    }
}

use nexus_agent::{CancellationToken, TurnEvent, TurnOutcome};
use tokio::sync::mpsc::unbounded_channel;

#[tokio::test]
#[ignore = "appelle l'API réelle, payante : à lancer à la main"]
async fn should_stream_a_reply_when_calling_the_real_api() {
    // Arrange
    let mut agent = support::agent();
    let (sender, mut receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send(
            "Réponds seulement : bonjour.",
            None,
            &sender,
            &CancellationToken::new(),
        )
        .await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    let received_text = std::iter::from_fn(|| receiver.try_recv().ok())
        .any(|event| matches!(event, TurnEvent::TextDelta(_)));
    assert!(received_text);
}
