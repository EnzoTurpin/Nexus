//! Boucle d'un tour : requête, appels d'outil, requête suivante, jusqu'à la réponse finale.

use std::collections::{BTreeMap, BTreeSet};

use anthropic::types::beta::messages::BetaMessage;
use nexus_core::Autonomy;
use nexus_storage::ConversationId;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::outcome::Step;
use super::unexecuted::Skip;
use crate::budget::check_budget;
use crate::client::StreamOutcome;
use crate::compaction::context_tokens;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::request::build_request;
use crate::settings::TurnSettings;

/// Nombre maximal de séries d'appels d'outil dans un tour : borne le coût d'un tour qui boucle.
pub(super) const MAX_TOOL_ITERATIONS: usize = 10;

/// Ce que le tour a déjà fait : séries d'appels, exécutions par outil, outils fermés et
/// taille du contexte de la dernière réponse.
#[derive(Default)]
pub(super) struct TurnState {
    iterations: usize,
    executed: BTreeMap<&'static str, usize>,
    closed: BTreeSet<&'static str>,
    /// La conversation contient un texte écrit par n'importe qui, rendu par un outil dans ce tour ou
    /// un tour précédent.
    has_read_outside: bool,
    last_context_tokens: u64,
}

impl TurnState {
    /// État d'un tour qui commence dans une conversation où un contenu extérieur a été lu, ou non.
    pub(super) fn starting(has_read_outside: bool) -> Self {
        Self {
            has_read_outside,
            ..Self::default()
        }
    }

    /// Taille du contexte de la dernière réponse complète du tour.
    pub(super) const fn last_context_tokens(&self) -> u64 {
        self.last_context_tokens
    }

    /// Nombre d'exécutions de `tool` dans ce tour : les réussites, ou toutes les tentatives pour
    /// un outil qui agit hors de la base.
    pub(super) fn executed(&self, tool: &str) -> usize {
        self.executed.get(tool).copied().unwrap_or_default()
    }

    /// État d'un tour dont la dernière réponse avait un contexte de `tokens` jetons.
    #[cfg(test)]
    pub(super) fn with_context_tokens(tokens: u64) -> Self {
        Self {
            last_context_tokens: tokens,
            ..Self::default()
        }
    }

    pub(super) fn record_execution(&mut self, tool: &'static str) {
        *self.executed.entry(tool).or_default() += 1;
    }

    /// Le tour a lu un contenu extérieur, qui peut contenir un texte piégé.
    pub(super) const fn record_outside_content(&mut self) {
        self.has_read_outside = true;
    }

    /// Réglages à appliquer à la suite de la conversation : après un contenu extérieur, le mode Libre ne
    /// dispense plus de demander (ADR-0018, D6).
    pub(super) const fn guarded(&self, settings: TurnSettings) -> TurnSettings {
        if self.has_read_outside {
            TurnSettings {
                autonomy: Autonomy::Cautious,
                ..settings
            }
        } else {
            settings
        }
    }

    /// Ferme `tool` jusqu'à la fin du tour : l'utilisateur a refusé l'autorisation du système.
    pub(super) fn close(&mut self, tool: &'static str) {
        self.closed.insert(tool);
    }

    pub(super) fn is_closed(&self, tool: &str) -> bool {
        self.closed.contains(tool)
    }
}

impl Agent {
    /// Mène le tour jusqu'à sa fin ; le message de l'utilisateur est déjà enregistré.
    pub(super) async fn run_turn(
        &self,
        conversation: ConversationId,
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnOutcome, AgentError> {
        loop {
            if state.iterations > 0 {
                // Chaque requête coûte : le budget est revérifié avant chacune.
                let now = self.clock.now();
                check_budget(&self.store, now, self.settings().monthly_budget, events).await?;
            }
            let Some(message) = self.next_reply(conversation, events, cancel).await? else {
                return Ok(TurnOutcome::Cancelled);
            };
            state.last_context_tokens = context_tokens(&message.usage);
            let calls = match self.settle(conversation, message).await? {
                Step::Done(outcome) => return Ok(outcome),
                Step::Calls(calls) => calls,
            };
            if state.iterations == MAX_TOOL_ITERATIONS {
                tracing::warn!("limite d'appels d'outil atteinte");
                self.answer_unexecuted(conversation, &calls, Skip::ToolLimit)
                    .await?;
                return Ok(TurnOutcome::ToolLimitReached);
            }
            state.iterations += 1;
            let series = self.answer_calls(&calls, state, events, cancel).await;
            if state.has_read_outside {
                // Avant les résultats : un texte extérieur n'entre jamais dans une conversation sans
                // marque, même si NEXUS s'arrête ici.
                let now = self.clock.now();
                let marked = self
                    .store
                    .run(move |store| store.mark_outside_content(conversation, now));
                marked.await?;
            }
            if let Some(outcome) = self.finish_series(conversation, series, cancel).await? {
                return Ok(outcome);
            }
        }
    }

    /// Envoie la conversation et rend la réponse complète, ou rien si l'utilisateur l'a
    /// interrompue ; le coût d'une réponse interrompue est estimé et enregistré.
    async fn next_reply(
        &self,
        conversation: ConversationId,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<Option<BetaMessage>, AgentError> {
        let context = self
            .store
            .run(move |store| store.request_context(conversation))
            .await?;
        let params = build_request(&context)?;
        match self.client.stream(params, cancel, events).await? {
            StreamOutcome::Completed(message) => Ok(Some(*message)),
            StreamOutcome::Interrupted { partial, error } => {
                self.record_interrupted(&partial).await?;
                error.map_or(Ok(None), Err)
            }
        }
    }
}
