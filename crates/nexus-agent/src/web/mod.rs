//! Accès au web (ADR-0019), par des requêtes à part qui ne contiennent jamais la conversation. Un petit
//! modèle cherche ou lit une page, et en rend un résumé.

use std::sync::Arc;
use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason,
    BetaToolUnion, MessageCreateParams,
};
use anthropic::types::messages::Model;
use nexus_core::{Clock, MicroUsd};
use nexus_storage::UsageRecord;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use crate::budget::is_exhausted;
use crate::client::{ModelClient, StreamOutcome};
use crate::error::AgentError;
use crate::store::SharedStore;
use crate::usage::{estimated_records, usage_records};

pub(crate) mod address;
mod page;
mod search;

pub(crate) use page::PageFailure;

/// Modèle qui lit les résultats : quarante fois moins cher que le modèle principal.
const WEB_MODEL: Model = Model::ClaudeHaiku5_5;
const MAX_TOKENS: i64 = 4_000;
/// Au-delà, la requête est abandonnée : la réponse attend.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Page citée par la recherche.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WebSource {
    pub(crate) title: String,
    pub(crate) url: String,
}

/// Ce que la recherche a donné. Le sujet cherché est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WebFindings {
    pub(crate) summary: String,
    pub(crate) sources: Vec<WebSource>,
}

/// Accès au web au nom d'un profil : son budget est vérifié avant, son coût enregistré
/// après.
pub(crate) struct WebSearcher {
    pub(crate) client: ModelClient,
    pub(crate) store: SharedStore,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) monthly_budget: Option<MicroUsd>,
    /// Arrêt d'urgence.
    pub(crate) cancel: CancellationToken,
}

impl WebSearcher {
    /// Cherche `query`.
    pub(crate) async fn search(&self, query: &str) -> Result<WebFindings, AgentError> {
        search::findings(&self.ask(search::request(query)).await?)
    }

    /// Lit la page `url` pour répondre à `question`. L'appelant a vérifié d'où vient l'adresse.
    pub(crate) async fn read_page(&self, url: &str, question: &str) -> Result<String, PageFailure> {
        page::reading(&self.ask(page::request(url, question)).await?, url)
    }

    /// Refuse une requête quand le budget du mois est épuisé.
    pub(crate) async fn check_budget(&self) -> Result<(), AgentError> {
        if is_exhausted(&self.store, self.clock.now(), self.monthly_budget).await? {
            return Err(AgentError::BudgetExhausted);
        }
        Ok(())
    }

    /// Réponse complète du petit modèle. L'arrêt d'urgence interrompt la requête, mais ce futur se mène
    /// jusqu'au bout : il enregistre d'abord le coût.
    async fn ask(&self, params: MessageCreateParams) -> Result<BetaMessage, AgentError> {
        let cancel = self.cancel.child_token();
        self.check_budget().await?;
        // Le texte n'est pas une réponse à afficher : personne n'écoute.
        let (silent, _ignored) = unbounded_channel();
        let reply = self.client.stream(params, &cancel, &silent);
        tokio::pin!(reply);
        let (outcome, is_late) = tokio::select! {
            outcome = &mut reply => (outcome?, false),
            () = tokio::time::sleep(TIMEOUT) => {
                cancel.cancel();
                (reply.await?, true)
            }
        };
        let default_model = WEB_MODEL;
        match outcome {
            StreamOutcome::Completed(message) => {
                let served = message.model.as_str();
                match usage_records(&message.usage, default_model.as_str(), served) {
                    Ok(records) => self.save_usage(records).await?,
                    Err(error) => tracing::warn!(%error, "coût d'une requête web illisible"),
                }
                Ok(*message)
            }
            StreamOutcome::Interrupted { partial, error } => {
                self.save_usage(estimated_records(&partial, &default_model)?)
                    .await?;
                Err(match error {
                    Some(error) => error,
                    None if is_late => AgentError::Timeout,
                    None => AgentError::InvalidResponse,
                })
            }
        }
    }

    async fn save_usage(&self, records: Vec<UsageRecord>) -> Result<(), AgentError> {
        let now = self.clock.now();
        self.store
            .run(move |store| {
                records
                    .iter()
                    .try_for_each(|record| store.record_usage(record, now))
            })
            .await
    }
}

/// Requête à part : `text` est son seul message, et `tool` son seul outil.
fn request(
    text: &str,
    instructions: String,
    tool: impl Into<BetaToolUnion>,
) -> MessageCreateParams {
    MessageCreateParams::new(WEB_MODEL, [BetaMessageParam::user(text)], MAX_TOKENS)
        .system(instructions)
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low))
        .tools([tool.into()])
}

/// Vrai si le petit modèle a fini de répondre, ou atteint sa longueur maximale.
fn is_answered(message: &BetaMessage) -> bool {
    matches!(
        message.stop_reason,
        Some(BetaStopReason::EndTurn | BetaStopReason::MaxTokens)
    )
}
