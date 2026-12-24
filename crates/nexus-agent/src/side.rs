//! Requêtes à part (ADR-0019, ADR-0022) : elles ne contiennent jamais la conversation, et leur coût
//! compte dans le budget du profil.

use std::sync::Arc;
use std::time::Duration;

use anthropic::types::beta::messages::{BetaMessage, BetaStopReason, MessageCreateParams};
use anthropic::types::messages::Model;
use nexus_core::{Clock, MicroUsd};
use nexus_storage::UsageRecord;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use crate::budget::{SpendCap, is_exhausted, is_spent};
use crate::client::{ModelClient, StreamOutcome};
use crate::error::AgentError;
use crate::store::SharedStore;
use crate::usage::{estimated_records, usage_records};

/// Au-delà, la requête est abandonnée : la réponse attend.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Envoi de requêtes à part au nom d'un profil : son budget est vérifié avant, leur coût enregistré
/// après.
#[derive(Clone)]
pub(crate) struct SideRequests {
    pub(crate) client: ModelClient,
    pub(crate) store: SharedStore,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) monthly_budget: Option<MicroUsd>,
    /// Plafond de la routine en cours, s'il y en a une.
    pub(crate) cap: Option<SpendCap>,
    /// Plafond de la tâche suivie par un plan, s'il y en a une.
    pub(crate) task_cap: Option<SpendCap>,
    /// Arrêt d'urgence.
    pub(crate) cancel: CancellationToken,
}

impl SideRequests {
    /// Refuse une requête quand le budget du mois, le plafond de la routine ou celui de la tâche est épuisé.
    pub(crate) async fn check_budget(&self) -> Result<(), AgentError> {
        if is_spent(&self.store, self.cap).await?
            || is_spent(&self.store, self.task_cap).await?
            || is_exhausted(&self.store, self.clock.now(), self.monthly_budget).await?
        {
            return Err(AgentError::BudgetExhausted);
        }
        Ok(())
    }

    /// Réponse complète de `model`, celui que `params` demande. L'arrêt d'urgence interrompt la
    /// requête, mais ce futur se mène jusqu'au bout : il enregistre d'abord le coût.
    pub(crate) async fn ask(
        &self,
        params: MessageCreateParams,
        model: &Model,
    ) -> Result<BetaMessage, AgentError> {
        Ok(self.ask_priced(params, model).await?.0)
    }

    /// Comme [`Self::ask`], avec le coût de la réponse.
    pub(crate) async fn ask_priced(
        &self,
        params: MessageCreateParams,
        model: &Model,
    ) -> Result<(BetaMessage, MicroUsd), AgentError> {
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
        match outcome {
            StreamOutcome::Completed(message) => {
                let usage = usage_records(&message.usage, model.as_str(), message.model.as_str());
                let records = usage.unwrap_or_else(|error| {
                    tracing::warn!(%error, "coût d'une requête à part illisible");
                    Vec::new()
                });
                let cost = records
                    .iter()
                    .fold(MicroUsd::from_micros(0), |sum, record| {
                        sum.saturating_add(record.cost)
                    });
                self.save_usage(records).await?;
                Ok((*message, cost))
            }
            StreamOutcome::Interrupted { partial, error } => {
                self.save_usage(estimated_records(&partial, model)?).await?;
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

/// Vrai si le modèle a fini de répondre, ou atteint sa longueur maximale.
pub(crate) fn is_answered(message: &BetaMessage) -> bool {
    matches!(
        message.stop_reason,
        Some(BetaStopReason::EndTurn | BetaStopReason::MaxTokens)
    )
}
