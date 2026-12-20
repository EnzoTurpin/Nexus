//! Compaction réelle contre l'API Claude, lancée à la main parce qu'elle coûte quelques centimes :
//!
//! ```text
//! cargo test -p nexus-agent compaction_live -- --ignored
//! ```
//!
//! Elle vérifie ce que les tests simulés ne peuvent pas voir : après un résumé qui garde le
//! dernier tour, la réflexion de ce tour reste valide. La vérification de l'historique est mise
//! en mode erreur : un bloc devenu invalide ferait échouer la requête au lieu d'être écarté.
//! La clé est lue dans `ANTHROPIC_API_KEY` (voir `.env.example`).

use std::sync::{Arc, Mutex};

use anthropic::types::beta::messages::{
    BetaMessage, BetaMessageParam, BetaStopReason, BetaThinkingBlockBinding,
    BetaThinkingConfigAdaptive, BetaThinkingConfigParam, BetaThinkingPrefixMismatchBehavior,
    MessageCreateParams,
};
use nexus_storage::{ConversationId, ProfileStore, RequestContext};
use secrecy::SecretString;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use crate::agent::Agent;
use crate::client::{ModelClient, StreamOutcome};
use crate::compaction::{Cut, build_compaction_request, cut_point, summary};
use crate::date_message::date_message;
use crate::history::encode;
use crate::request::build_request;
use crate::test_support::{agent_with, now, settings};

const QUESTION: &str = "Réfléchis avant de répondre : combien de nombres premiers y a-t-il entre \
100 et 150 ? Donne seulement le nombre.";

fn client() -> ModelClient {
    // Pas d'`expect` sur le résultat : son message afficherait une clé qui n'est pas en UTF-8.
    let Ok(key) = std::env::var("ANTHROPIC_API_KEY") else {
        panic!("ANTHROPIC_API_KEY absente ou illisible");
    };
    ModelClient::new(&SecretString::from(key)).expect("client construit")
}

/// Même requête, avec une vérification de l'historique qui échoue au lieu d'écarter un bloc.
fn strict(params: MessageCreateParams) -> MessageCreateParams {
    let binding = BetaThinkingBlockBinding::new()
        .prefix_mismatch_behavior(BetaThinkingPrefixMismatchBehavior::Error);
    params.thinking(BetaThinkingConfigParam::Adaptive(
        BetaThinkingConfigAdaptive::new().block_binding(binding),
    ))
}

async fn stream(client: &ModelClient, params: MessageCreateParams) -> BetaMessage {
    let (sender, _receiver) = unbounded_channel();
    match client
        .stream(params, &CancellationToken::new(), &sender)
        .await
    {
        Ok(StreamOutcome::Completed(message)) => *message,
        Ok(StreamOutcome::Interrupted { error, .. }) => panic!("réponse interrompue : {error:?}"),
        Err(error) => panic!("requête refusée : {error:?}"),
    }
}

async fn two_turns(agent: &mut Agent) {
    let (sender, _receiver) = unbounded_channel();
    for _ in 0..2 {
        agent
            .send(QUESTION, &settings(), &sender, &CancellationToken::new())
            .await
            .expect("tour mené");
    }
}

fn conversation(store: &Mutex<ProfileStore>) -> ConversationId {
    let store = store.lock().expect("verrou libre");
    store
        .current_conversation()
        .expect("conversation lue")
        .expect("conversation ouverte")
}

/// Résume le premier tour et garde le second ; rend vrai si le tour gardé contient une réflexion.
async fn compact_keeping_last_turn(client: &ModelClient, store: &Mutex<ProfileStore>) -> bool {
    let conversation = conversation(store);
    let context = store
        .lock()
        .expect("verrou libre")
        .request_context(conversation)
        .expect("contexte lu");
    let Cut::Keep {
        summarized,
        first_kept,
    } = cut_point(&context.messages, 1)
    else {
        panic!("le dernier tour devrait pouvoir être gardé");
    };
    let kept_thinking = context.messages[summarized..]
        .iter()
        .any(|message| message.body.contains(r#""type":"thinking""#));
    let request = build_compaction_request(&context, summarized).expect("requête construite");
    let reply = stream(client, strict(request)).await;
    let compaction = summary(&reply, Some(first_kept))
        .expect("résumé lu")
        .expect("résumé présent");
    store
        .lock()
        .expect("verrou libre")
        .append_compaction(conversation, &compaction, now())
        .expect("résumé enregistré");
    kept_thinking
}

/// Contexte de la requête suivante, après un nouveau message de l'utilisateur et la date.
fn next_turn_context(store: &Arc<Mutex<ProfileStore>>) -> RequestContext {
    let conversation = conversation(store);
    let mut store = store.lock().expect("verrou libre");
    for message in [
        BetaMessageParam::user("Et entre 150 et 200 ?"),
        date_message(now()),
    ] {
        let message = encode(&message).expect("encodé");
        store
            .append_message(conversation, &message, now())
            .expect("message ajouté");
    }
    store.request_context(conversation).expect("contexte lu")
}

#[tokio::test]
#[ignore = "appelle l'API réelle, payante : à lancer à la main"]
async fn should_keep_thinking_valid_when_last_turn_kept_after_compaction() {
    // Arrange
    let client = client();
    let (mut agent, store) = agent_with(self::client());
    two_turns(&mut agent).await;
    let kept_thinking = compact_keeping_last_turn(&client, &store).await;
    let context = next_turn_context(&store);

    // Act
    let reply = stream(&client, strict(build_request(&context).expect("requête"))).await;

    // Assert
    assert!(
        kept_thinking,
        "le tour gardé devrait contenir une réflexion"
    );
    assert_eq!(reply.stop_reason, Some(BetaStopReason::EndTurn));
    assert!(reply.input_transformations.unwrap_or_default().is_empty());
}
