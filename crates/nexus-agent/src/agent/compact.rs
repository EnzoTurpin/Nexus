//! Compaction après un tour (ADR-0011) : la réponse est déjà enregistrée, un échec ici ne la
//! remet pas en cause et la compaction est retentée au tour suivant.

use anthropic::types::beta::messages::MessageCreateParams;
use nexus_storage::{ConversationId, NewCompaction, Seq};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::retry::AfterFailure;
use super::turn::TurnState;
use crate::budget::check_budget;
use crate::client::StreamOutcome;
use crate::compaction::{Cut, KEEP_TURNS, build_compaction_request, cut_point, summary};
use crate::configuration::current_configuration;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome, emit};
use crate::settings::TurnSettings;

/// Vrai quand le tour s'est fini avec une réponse enregistrée et un contexte d'au moins
/// `threshold` jetons.
pub(super) fn needs_compaction(outcome: TurnOutcome, state: &TurnState, threshold: u64) -> bool {
    let settled = matches!(
        outcome,
        TurnOutcome::Completed | TurnOutcome::Truncated | TurnOutcome::ToolLimitReached
    );
    settled && state.last_context_tokens() >= threshold
}

/// Issue d'un essai de compaction terminé sans erreur.
enum Attempt {
    Compacted,
    NoSummary,
    Cancelled,
}

impl Agent {
    /// Résume la conversation en gardant ses derniers tours. Un échec est journalisé, pas
    /// propagé : l'issue du tour reste celle de la réponse déjà enregistrée. Le résumé est
    /// retenté quand le contexte a grossi, et la conversation archivée après trois échecs.
    pub(super) async fn compact_after_turn(
        &mut self,
        conversation: ConversationId,
        tokens: u64,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) {
        match self.compact(conversation, settings, events, cancel).await {
            Ok(Attempt::Compacted) => self.compaction_retry.record_success(),
            Ok(Attempt::Cancelled) => tracing::info!("compaction interrompue par l'utilisateur"),
            Err(AgentError::BudgetExhausted) => {
                tracing::info!("budget épuisé : compaction reportée au prochain tour");
            }
            Ok(Attempt::NoSummary) => self.compaction_failed(conversation, tokens, events).await,
            Err(error) => {
                tracing::warn!(%error, "compaction échouée");
                self.compaction_failed(conversation, tokens, events).await;
            }
        }
    }

    async fn compaction_failed(
        &mut self,
        conversation: ConversationId,
        tokens: u64,
        events: &UnboundedSender<TurnEvent>,
    ) {
        match self.compaction_retry.record_failure(conversation, tokens) {
            AfterFailure::RetryLater => tracing::warn!("compaction reportée"),
            AfterFailure::GiveUp => {
                if let Err(error) = self.restart_conversation(conversation, events).await {
                    tracing::warn!(%error, "conversation non résumable mais non archivée");
                }
            }
        }
    }

    /// Archive une conversation que NEXUS ne parvient plus à résumer et en ouvre une nouvelle,
    /// sous la configuration courante : l'utilisateur en est prévenu.
    pub(super) async fn restart_conversation(
        &self,
        conversation: ConversationId,
        events: &UnboundedSender<TurnEvent>,
    ) -> Result<ConversationId, AgentError> {
        let configuration = current_configuration(&self.tools);
        let now = self.clock.now();
        let fresh = self
            .store
            .run(move |store| {
                store.archive_conversation(conversation, now)?;
                store.open_conversation(&configuration, now)
            })
            .await?;
        tracing::warn!("trois résumés échoués : conversation archivée et remplacée");
        emit(events, TurnEvent::ConversationRestarted);
        Ok(fresh)
    }

    async fn compact(
        &self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<Attempt, AgentError> {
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
            return Ok(if cancel.is_cancelled() {
                Attempt::Cancelled
            } else {
                Attempt::NoSummary
            });
        };
        let now = self.clock.now();
        self.store
            .run(move |store| store.append_compaction(conversation, &compaction, now))
            .await?;
        tracing::info!(kept = first_kept.is_some(), "conversation compactée");
        Ok(Attempt::Compacted)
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
