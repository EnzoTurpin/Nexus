//! Client de l'API : envoi d'une requête et lecture de la réponse en continu.

use anthropic::streaming::MessageStream;
use anthropic::types::beta::messages::{BetaMessage, BetaMessageStreamEvent, MessageCreateParams};
use anthropic::{ApiErrorKind, CallError, Client, StreamError};
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use crate::error::AgentError;
use crate::events::{TurnEvent, emit};

/// Ce qui était déjà parti ou arrivé quand une réponse s'est interrompue : de quoi estimer le coût
/// d'une réponse que l'API facture même inachevée (ADR-0012).
#[derive(Debug, Default)]
pub(crate) struct Partial {
    /// Réponse reçue jusque-là, si elle avait commencé.
    pub(crate) message: Option<Box<BetaMessage>>,
    /// Taille de la requête en caractères, si elle a pu partir sans réponse.
    pub(crate) request_chars: Option<usize>,
}

/// Issue de la lecture d'une réponse.
pub(crate) enum StreamOutcome {
    /// La réponse est complète.
    Completed(Box<BetaMessage>),
    /// La réponse s'est interrompue : annulée par l'utilisateur quand `error` est `None`.
    Interrupted {
        partial: Partial,
        error: Option<AgentError>,
    },
}

impl StreamOutcome {
    fn interrupted(message: Option<&BetaMessage>, error: Option<AgentError>) -> Self {
        let partial = Partial {
            message: message.cloned().map(Box::new),
            request_chars: None,
        };
        Self::Interrupted { partial, error }
    }
}

/// Ce qui arrive en premier : l'annulation ou l'étape attendue.
enum Race<T> {
    Cancelled,
    Done(T),
}

async fn race<T>(cancel: &CancellationToken, step: impl Future<Output = T>) -> Race<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Race::Cancelled,
        value = step => Race::Done(value),
    }
}

/// Client de l'API Claude.
pub(crate) struct ModelClient {
    client: Client,
}

impl ModelClient {
    /// Client qui s'authentifie avec `api_key`. Il ne lit aucune variable `ANTHROPIC_*` ; seuls
    /// les réglages de proxy du système et `HTTPS_PROXY` s'appliquent, TLS restant de bout en bout.
    pub(crate) fn new(api_key: &SecretString) -> Result<Self, AgentError> {
        let client = Client::builder()
            .api_key(api_key.expose_secret())
            .build()
            .map_err(|_| {
                // Le texte de l'erreur n'est pas journalisé : il pourrait citer la configuration.
                tracing::warn!("le client de l'API n'a pas pu être construit");
                AgentError::InvalidApiKey
            })?;
        Ok(Self { client })
    }

    #[cfg(test)]
    pub(crate) const fn from_client(client: Client) -> Self {
        Self { client }
    }

    /// Envoie `params` et relaie le texte de la réponse dans `events` au fil de l'eau.
    ///
    /// Une erreur après l'envoi n'est pas renvoyée en `Err` mais dans
    /// [`StreamOutcome::Interrupted`], avec ce qui était reçu, pour que son coût soit enregistré.
    pub(crate) async fn stream(
        &self,
        params: MessageCreateParams,
        cancel: &CancellationToken,
        events: &UnboundedSender<TurnEvent>,
    ) -> Result<StreamOutcome, AgentError> {
        if cancel.is_cancelled() {
            return Ok(StreamOutcome::interrupted(None, None));
        }
        let request_chars = serde_json::to_string(&params)
            .map_err(|_| AgentError::Encoding)?
            .chars()
            .count();
        let call = self
            .client
            .beta()
            .messages()
            .create_stream(params)
            .accumulate();
        let stream = match race(cancel, call.into_future()).await {
            // La requête est peut-être déjà partie : son entrée sera estimée.
            Race::Cancelled => {
                let partial = Partial {
                    message: None,
                    request_chars: Some(request_chars),
                };
                return Ok(StreamOutcome::Interrupted {
                    partial,
                    error: None,
                });
            }
            Race::Done(opened) => opened.map_err(call_error)?,
        };
        Ok(read(stream, cancel, events).await)
    }
}

/// Lit la réponse jusqu'au bout, ou jusqu'à son annulation ou sa coupure.
async fn read(
    mut stream: MessageStream<BetaMessageStreamEvent>,
    cancel: &CancellationToken,
    events: &UnboundedSender<TurnEvent>,
) -> StreamOutcome {
    tracing::debug!(
        request_id = stream.request_id(),
        "réponse de l'API en cours"
    );
    loop {
        let event = match race(cancel, stream.try_next()).await {
            Race::Cancelled => return StreamOutcome::interrupted(stream.message_so_far(), None),
            Race::Done(Err(error)) => {
                let error = stream_error(&error);
                return StreamOutcome::interrupted(stream.message_so_far(), Some(error));
            }
            Race::Done(Ok(event)) => event,
        };
        let Some(event) = event else { break };
        if let Some(text) = event.text_delta() {
            emit(events, TurnEvent::TextDelta(text.to_owned()));
        }
    }
    let snapshot = stream.message_so_far().cloned();
    match stream.final_message().await {
        Ok(message) => {
            log_transformations(&message);
            StreamOutcome::Completed(Box::new(message))
        }
        Err(error) => StreamOutcome::interrupted(snapshot.as_ref(), Some(stream_error(&error))),
    }
}

/// Signale chaque bloc que l'API a retiré de l'historique : une anomalie à corriger (ADR-0011).
fn log_transformations(message: &BetaMessage) {
    let dropped = message.input_transformations.as_ref().map_or(0, Vec::len);
    if dropped > 0 {
        tracing::warn!(dropped, "l'API a écarté des blocs de l'historique");
    }
}

fn api_kind_error(kind: &ApiErrorKind, status: u16) -> AgentError {
    match kind {
        ApiErrorKind::Authentication => AgentError::InvalidApiKey,
        ApiErrorKind::PaymentRequired => AgentError::CreditExhausted,
        ApiErrorKind::RateLimit => AgentError::RateLimited,
        ApiErrorKind::Overloaded | ApiErrorKind::ServiceUnavailable => AgentError::Overloaded,
        _ => AgentError::Api { status },
    }
}

/// Convertit une erreur d'appel sans garder son texte, qui peut citer la réponse de l'API.
fn call_error(error: CallError) -> AgentError {
    let converted = match &error {
        CallError::Api(api) => api_kind_error(&api.kind(), api.status().as_u16()),
        CallError::Timeout(_) => AgentError::Timeout,
        CallError::Connection(_) | CallError::Request(_) => AgentError::Network,
        _ => AgentError::InvalidResponse,
    };
    tracing::warn!(error = %converted, "l'appel à l'API a échoué");
    converted
}

/// Convertit une erreur survenue pendant la lecture de la réponse, sans garder son texte.
fn stream_error(error: &StreamError) -> AgentError {
    let converted = match error {
        // Une erreur inconnue en cours de réponse n'est pas une surcharge : la réessayer à
        // l'identique échouerait encore, aux frais du profil.
        StreamError::Event(event) => match api_kind_error(&event.kind(), 0) {
            AgentError::Api { .. } => AgentError::InvalidResponse,
            known => known,
        },
        StreamError::Timeout(_) => AgentError::Timeout,
        StreamError::Connection(_) => AgentError::Network,
        _ => AgentError::InvalidResponse,
    };
    tracing::warn!(error = %converted, "la lecture de la réponse a échoué");
    converted
}

#[cfg(test)]
mod tests {
    use anthropic::ErrorType;
    use anthropic::transport::TransportError;
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::beta::messages::{BetaMessageParam, BetaStopReason};
    use serde_json::{Value, json};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::betas::betas;
    use crate::model::MODEL;
    use crate::test_support::{
        mock_client, mock_client_with_timer, push_open_stream, reply, reply_events,
    };

    fn params() -> MessageCreateParams {
        MessageCreateParams::new(MODEL, [BetaMessageParam::user("Bonjour")], 100).betas(betas())
    }

    fn received_text(receiver: &mut UnboundedReceiver<TurnEvent>) -> String {
        let mut text = String::new();
        while let Ok(TurnEvent::TextDelta(delta)) = receiver.try_recv() {
            text.push_str(&delta);
        }
        text
    }

    async fn stream_with(mock: &MockHttpClient) -> Result<StreamOutcome, AgentError> {
        let (sender, _receiver) = unbounded_channel();
        mock_client(mock)
            .stream(params(), &CancellationToken::new(), &sender)
            .await
    }

    #[tokio::test]
    async fn should_forward_text_deltas_when_streaming() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Bonjour à toi", "end_turn"));
        let (sender, mut receiver) = unbounded_channel();

        // Act
        let outcome = mock_client(&mock)
            .stream(params(), &CancellationToken::new(), &sender)
            .await;

        // Assert
        assert!(outcome.is_ok());
        assert_eq!(received_text(&mut receiver), "Bonjour à toi");
    }

    #[tokio::test]
    async fn should_return_final_message_when_stream_completes() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Oui", "end_turn"));

        // Act
        let outcome = stream_with(&mock).await;

        // Assert
        let Ok(StreamOutcome::Completed(message)) = outcome else {
            panic!("réponse complète attendue");
        };
        assert_eq!(message.stop_reason, Some(BetaStopReason::EndTurn));
    }

    #[tokio::test]
    async fn should_send_beta_headers_when_streaming() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_message_stream(reply("Oui", "end_turn"));

        // Act
        stream_with(&mock).await.expect("réponse reçue");

        // Assert
        let header = mock.requests()[0]
            .header("anthropic-beta")
            .map(str::to_owned);
        assert_eq!(
            header.as_deref(),
            Some("server-side-fallback-2026-07-01,thinking-binding-controls-2026-08-01")
        );
    }

    #[tokio::test]
    async fn should_map_rate_limit_when_api_returns_429() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_api_error(429, ErrorType::RateLimit, "trop de requêtes");

        // Act
        let result = stream_with(&mock).await;

        // Assert
        assert!(matches!(result, Err(AgentError::RateLimited)));
    }

    #[tokio::test]
    async fn should_map_invalid_key_when_api_returns_401() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_api_error(401, ErrorType::Authentication, "clé refusée");

        // Act
        let result = stream_with(&mock).await;

        // Assert
        assert!(matches!(result, Err(AgentError::InvalidApiKey)));
    }

    #[tokio::test]
    async fn should_map_credit_exhausted_when_api_returns_402() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_api_error(402, ErrorType::Billing, "crédit épuisé");

        // Act
        let result = stream_with(&mock).await;

        // Assert
        assert!(matches!(result, Err(AgentError::CreditExhausted)));
    }

    #[tokio::test]
    async fn should_keep_only_status_when_api_returns_unexpected_error() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_api_error(404, ErrorType::NotFound, "introuvable");

        // Act
        let result = stream_with(&mock).await;

        // Assert
        assert!(matches!(result, Err(AgentError::Api { status: 404 })));
    }

    fn error_event(kind: &str) -> [(&'static str, Value); 1] {
        [(
            "error",
            json!({ "type": "error", "error": { "type": kind, "message": "erreur" } }),
        )]
    }

    async fn interruption_error(mock: &MockHttpClient) -> Option<AgentError> {
        match stream_with(mock).await {
            Ok(StreamOutcome::Interrupted { error, .. }) => error,
            _ => None,
        }
    }

    #[tokio::test]
    async fn should_map_overloaded_when_stream_sends_overloaded_event() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_events(error_event("overloaded_error"));

        // Act
        let error = interruption_error(&mock).await;

        // Assert
        assert!(matches!(error, Some(AgentError::Overloaded)));
    }

    #[tokio::test]
    async fn should_map_invalid_response_when_stream_sends_unexpected_error_event() {
        // Arrange
        let mock = MockHttpClient::new();
        mock.push_events(error_event("invalid_request_error"));

        // Act
        let error = interruption_error(&mock).await;

        // Assert
        assert!(matches!(error, Some(AgentError::InvalidResponse)));
    }

    #[tokio::test]
    async fn should_return_cancelled_when_token_cancelled() {
        // Arrange
        let mock = MockHttpClient::new();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let (sender, _receiver) = unbounded_channel();

        // Act
        let outcome = mock_client(&mock).stream(params(), &cancel, &sender).await;

        // Assert
        let Ok(StreamOutcome::Interrupted {
            partial,
            error: None,
        }) = outcome
        else {
            panic!("annulation attendue");
        };
        assert!(partial.message.is_none() && partial.request_chars.is_none());
        assert!(mock.requests().is_empty());
    }

    #[tokio::test]
    async fn should_keep_partial_message_when_cancelled_during_reply() {
        // Arrange
        let mock = MockHttpClient::new();
        push_open_stream(&mock, "Début");
        let cancel = CancellationToken::new();
        let (sender, mut receiver) = unbounded_channel();
        let canceller = cancel.clone();
        let watcher = tokio::spawn(async move {
            if receiver.recv().await.is_some() {
                canceller.cancel();
            }
        });

        // Act
        let outcome = mock_client_with_timer(&mock)
            .stream(params(), &cancel, &sender)
            .await;

        // Assert
        watcher.await.expect("surveillance terminée");
        let Ok(StreamOutcome::Interrupted {
            partial:
                Partial {
                    message: Some(message),
                    ..
                },
            error: None,
        }) = outcome
        else {
            panic!("annulation avec réponse partielle attendue");
        };
        assert_eq!(message.usage.input_tokens, 1_000);
    }

    #[tokio::test]
    async fn should_keep_partial_message_when_stream_breaks_during_reply() {
        // Arrange
        let mock = MockHttpClient::new();
        let mut events = reply_events("Début de réponse");
        events.truncate(3);
        mock.push_events_then_error(events, TransportError::io("connexion coupée"));

        // Act
        let outcome = stream_with(&mock).await;

        // Assert
        let Ok(StreamOutcome::Interrupted {
            partial: Partial {
                message: Some(_), ..
            },
            error: Some(error),
        }) = outcome
        else {
            panic!("interruption avec réponse partielle attendue");
        };
        assert!(matches!(
            error,
            AgentError::Network | AgentError::InvalidResponse
        ));
    }
}
