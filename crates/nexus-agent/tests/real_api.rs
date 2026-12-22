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

    use nexus_agent::confirmation::{
        ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer,
    };
    use nexus_agent::{Agent, AppLauncher, NoApplications, SecretString, TurnSettings};
    use nexus_core::{Autonomy, CapabilitySet, SystemClock};
    use nexus_storage::ProfileStore;

    /// Agent et émetteur de ses réglages : l'émetteur doit vivre aussi longtemps que l'agent.
    pub fn agent() -> (Agent, tokio::sync::watch::Sender<TurnSettings>) {
        // Pas d'`expect` sur le résultat : son message afficherait une clé qui n'est pas en UTF-8.
        let Ok(key) = std::env::var("ANTHROPIC_API_KEY") else {
            panic!("ANTHROPIC_API_KEY absente ou illisible");
        };
        let store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        let (sender, receiver) = tokio::sync::watch::channel(settings());
        let launcher: Arc<dyn AppLauncher> = Arc::new(NoApplications);
        let agent = Agent::new(
            &SecretString::from(key),
            Arc::new(Mutex::new(store)),
            Arc::new(SystemClock),
            Arc::new(RejectAll),
            receiver,
            &launcher,
        )
        .expect("agent construit");
        (agent, sender)
    }

    /// Profil sans capacité : aucun outil ne s'exécute pendant ce test.
    pub fn settings() -> TurnSettings {
        TurnSettings {
            monthly_budget: None,
            autonomy: Autonomy::Cautious,
            capabilities: CapabilitySet::empty(),
        }
    }

    struct RejectAll;

    impl Confirmer for RejectAll {
        fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
            Box::pin(async { ConfirmationAnswer::Rejected })
        }
    }
}

use nexus_agent::{CancellationToken, TurnEvent, TurnOutcome};
use tokio::sync::mpsc::unbounded_channel;

#[tokio::test]
#[ignore = "appelle l'API réelle, payante : à lancer à la main"]
async fn should_stream_a_reply_when_calling_the_real_api() {
    // Arrange
    let (mut agent, _settings) = support::agent();
    let (sender, mut receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send(
            "Réponds seulement : bonjour.",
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
