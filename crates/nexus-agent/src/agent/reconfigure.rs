//! Changement de configuration (ADR-0011) : après une mise à jour du prompt système ou des
//! outils, la conversation est entièrement résumée avec son ancienne configuration, puis passe à
//! la nouvelle.

use nexus_storage::{Configuration, ConversationId, RequestContext};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use crate::compaction::build_compaction_request;
use crate::configuration::current_configuration;
use crate::error::AgentError;
use crate::events::TurnEvent;
use crate::settings::TurnSettings;

impl Agent {
    /// Applique la configuration courante à la conversation, si elle a changé, et rend la
    /// conversation où continuer. Une conversation encore vide est remplacée ; une autre est
    /// résumée d'abord. Un échec du résumé est journalisé : le tour garde l'ancienne
    /// configuration et le changement est retenté au tour suivant.
    pub(super) async fn reconfigure(
        &self,
        conversation: ConversationId,
        settings: &TurnSettings,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<ConversationId, AgentError> {
        let configuration = current_configuration(&self.tools);
        let context = self
            .store
            .run(move |store| store.request_context(conversation))
            .await?;
        if context.configuration == configuration {
            return Ok(conversation);
        }
        if context.messages.is_empty() {
            let now = self.clock.now();
            return self
                .store
                .run(move |store| {
                    store.archive_conversation(conversation, now)?;
                    store.open_conversation(&configuration, now)
                })
                .await;
        }
        let attempt = self.compact_into(
            conversation,
            &context,
            configuration,
            settings,
            events,
            cancel,
        );
        match attempt.await {
            Ok(true) => tracing::info!("configuration de la conversation mise à jour"),
            Ok(false) => tracing::warn!("changement de configuration reporté au prochain tour"),
            Err(error) => {
                tracing::warn!(%error, "changement de configuration reporté au prochain tour");
            }
        }
        Ok(conversation)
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
