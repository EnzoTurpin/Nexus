//! Changement de configuration (ADR-0011) : après une mise à jour du prompt système ou des
//! outils, la conversation est entièrement résumée avec son ancienne configuration, puis passe à
//! la nouvelle.

use nexus_storage::{Configuration, ConversationId, MessageKind, RequestContext};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::retry::AfterFailure;
use crate::budget::check_budget;
use crate::compaction::build_compaction_request;
use crate::configuration::current_configuration;
use crate::error::AgentError;
use crate::events::TurnEvent;
use crate::settings::TurnSettings;

/// Vrai quand le contexte ne contient qu'un résumé complet, sans message après lui.
fn only_summaries(context: &RequestContext) -> bool {
    !context.messages.is_empty()
        && context
            .messages
            .iter()
            .all(|message| message.kind == MessageKind::Compaction)
}

impl Agent {
    /// Applique la configuration courante à la conversation, si elle a changé, et rend la
    /// conversation où continuer, ou `None` si l'utilisateur interrompt le résumé. Une
    /// conversation encore vide est remplacée ; une autre est résumée d'abord. Un échec du
    /// résumé est journalisé : le tour garde l'ancienne configuration et le changement est
    /// retenté au tour suivant, jusqu'à trois fois avant d'archiver la conversation.
    pub(super) async fn reconfigure(
        &mut self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<Option<ConversationId>, AgentError> {
        let configuration = current_configuration(&self.tools);
        let context = self
            .store
            .run(move |store| store.request_context(conversation))
            .await?;
        if context.configuration == configuration {
            return Ok(Some(conversation));
        }
        if only_summaries(&context) {
            self.change_after_summary(conversation, configuration).await;
            return Ok(Some(conversation));
        }
        if context.messages.is_empty() {
            let now = self.clock.now();
            let fresh = self.store.run(move |store| {
                store.archive_conversation(conversation, now)?;
                store.open_conversation(&configuration, now)
            });
            return fresh.await.map(Some);
        }
        let attempt = self.compact_into(
            conversation,
            &context,
            configuration,
            settings,
            events,
            cancel,
        );
        let attempt = attempt.await;
        let settled = self.settle_reconfiguration(conversation, attempt, events, cancel);
        let Some(conversation) = settled.await? else {
            return Ok(None);
        };
        // Le résumé a pu épuiser le budget : il est revérifié avant la requête du tour.
        check_budget(
            &self.store,
            self.clock.now(),
            settings.monthly_budget,
            events,
        )
        .await?;
        Ok(Some(conversation))
    }

    /// Suite d'un essai de changement de configuration : la conversation où continuer, ou `None`
    /// si l'utilisateur l'a interrompu.
    async fn settle_reconfiguration(
        &mut self,
        conversation: ConversationId,
        attempt: Result<bool, AgentError>,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<Option<ConversationId>, AgentError> {
        match attempt {
            Ok(true) => {
                tracing::info!("configuration de la conversation mise à jour");
                self.reconfigure_retry.record_success();
                return Ok(Some(conversation));
            }
            Ok(false) if cancel.is_cancelled() => {
                tracing::info!("changement de configuration interrompu par l'utilisateur");
                return Ok(None);
            }
            Err(AgentError::BudgetExhausted) => return Err(AgentError::BudgetExhausted),
            Ok(false) => tracing::warn!("changement de configuration sans résumé"),
            Err(error) => tracing::warn!(%error, "changement de configuration échoué"),
        }
        match self.reconfigure_retry.record_failure(conversation, 0) {
            AfterFailure::RetryLater => Ok(Some(conversation)),
            AfterFailure::GiveUp => self
                .restart_conversation(conversation, events)
                .await
                .map(Some),
        }
    }

    /// Change la configuration d'une conversation réduite à un résumé complet : rien de plus à
    /// résumer. Un échec est journalisé et retenté au tour suivant.
    async fn change_after_summary(
        &self,
        conversation: ConversationId,
        configuration: Configuration,
    ) {
        let now = self.clock.now();
        let change = self
            .store
            .run(move |store| store.change_configuration(conversation, &configuration, now));
        if let Err(error) = change.await {
            tracing::warn!(%error, "changement de configuration reporté au prochain tour");
        }
    }

    /// Résume toute la conversation, puis enregistre le résumé et `configuration` ensemble. Rend
    /// `false` sans résumé.
    async fn compact_into(
        &self,
        conversation: ConversationId,
        context: &RequestContext,
        configuration: Configuration,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<bool, AgentError> {
        let params = build_compaction_request(context, context.messages.len())?;
        let summary = self.request_summary(params, None, settings, events, cancel);
        let Some(compaction) = summary.await? else {
            return Ok(false);
        };
        let now = self.clock.now();
        self.store
            .run(move |store| {
                store.compact_and_reconfigure(conversation, &compaction, &configuration, now)
            })
            .await?;
        Ok(true)
    }
}
