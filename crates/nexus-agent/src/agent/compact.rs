//! Compaction après un tour (ADR-0011) : la réponse est déjà enregistrée, un échec ici ne la
//! remet pas en cause et la compaction est retentée au tour suivant.

use anthropic::types::beta::messages::MessageCreateParams;
use nexus_storage::{ConversationId, NewCompaction, Seq};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::turn::TurnState;
use crate::budget::check_budget;
use crate::client::StreamOutcome;
use crate::compaction::{
    COMPACT_AT_INPUT_TOKENS, Cut, KEEP_TURNS, build_compaction_request, cut_point, summary,
};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome, emit};
use crate::settings::TurnSettings;

/// Vrai quand le tour s'est fini avec une réponse enregistrée et un contexte trop long.
pub(super) fn needs_compaction(outcome: TurnOutcome, state: &TurnState) -> bool {
    let settled = matches!(
        outcome,
        TurnOutcome::Completed | TurnOutcome::Truncated | TurnOutcome::ToolLimitReached
    );
    settled && state.last_context_tokens() >= COMPACT_AT_INPUT_TOKENS
}

impl Agent {
    /// Résume la conversation en gardant ses derniers tours. Un échec est journalisé, pas
    /// propagé : l'issue du tour reste celle de la réponse déjà enregistrée.
    pub(super) async fn compact_after_turn(
        &self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) {
        match self.compact(conversation, settings, events, cancel).await {
            Ok(()) => {}
            Err(AgentError::BudgetExhausted) => {
                tracing::info!("budget épuisé : compaction reportée au prochain tour");
            }
            Err(error) => {
                tracing::warn!(%error, "compaction échouée : nouvel essai au prochain tour")
            }
        }
    }

    async fn compact(
        &self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<(), AgentError> {
        let context = self
            .store
            .run(move |store| store.request_context(conversation))
            .await?;
        let (summarized, first_kept) = match cut_point(&context.messages, KEEP_TURNS) {
            Cut::Keep {
                summarized,
                first_kept,
            } => (summarized, Some(first_kept)),
            Cut::Full => (context.messages.len(), None),
        };
        let params = build_compaction_request(&context, summarized)?;
        let request = self.request_summary(params, first_kept, settings, events, cancel);
        let Some(compaction) = request.await? else {
            return Ok(());
        };
        let now = self.clock.now();
        self.store
            .run(move |store| store.append_compaction(conversation, &compaction, now))
            .await?;
        tracing::info!(kept = first_kept.is_some(), "conversation compactée");
        Ok(())
    }

    /// Demande le résumé et enregistre son coût, même quand l'API n'en produit pas. Rend `None`
    /// sans résumé ou si l'utilisateur interrompt la demande.
    pub(super) async fn request_summary(
        &self,
        params: MessageCreateParams,
        first_kept: Option<Seq>,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<Option<NewCompaction>, AgentError> {
        let now = self.clock.now();
        check_budget(&self.store, now, settings.monthly_budget, events).await?;
        emit(events, TurnEvent::Compacting);
        // Le texte éventuel d'une réponse de compaction n'est pas une réponse à afficher.
        let (silent, _ignored) = unbounded_channel();
        match self.client.stream(params, cancel, &silent).await? {
            StreamOutcome::Completed(message) => {
                self.save_reply_usage(&message).await?;
                let found = summary(&message, first_kept)?;
                if found.is_none() {
                    tracing::warn!(stop_reason = ?message.stop_reason, "compaction sans résumé");
                }
                Ok(found)
            }
            StreamOutcome::Interrupted { partial, error } => {
                self.record_interrupted(&partial).await?;
                error.map_or(Ok(None), Err)
            }
        }
    }
}
