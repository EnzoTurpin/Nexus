//! Boucle d'un tour : requête, appels d'outil, requête suivante, jusqu'à la réponse finale.

use std::collections::{BTreeMap, BTreeSet};

use anthropic::types::beta::messages::BetaMessage;
use nexus_core::{Autonomy, CapabilitySet};
use nexus_storage::{ConversationId, MemorySource, MemoryWriter, OutsideContent, OutsideSource};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::call_audit::Rules;
use super::outcome::Step;
use super::outside_call::TurnLink;
use super::routine::CLOSED;
use crate::budget::{SpendCap, check_budget};
use crate::client::StreamOutcome;
use crate::compaction::context_tokens;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::request::build_request;
use crate::settings::TurnSettings;

/// Ce que le tour a déjà fait : séries d'appels, exécutions par outil, outils fermés et
/// taille du contexte de la dernière réponse.
#[derive(Default)]
pub(super) struct TurnState {
    iterations: usize,
    executed: BTreeMap<&'static str, usize>,
    closed: BTreeSet<&'static str>,
    /// Textes écrits par n'importe qui que la conversation contient, rendus par un outil dans ce
    /// tour ou un tour précédent.
    outside: OutsideContent,
    last_context_tokens: u64,
    /// Plafond de la routine, si c'en est une.
    routine: Option<SpendCap>,
    /// Plafond de la tâche, dès que Claude en montre le plan.
    task: Option<SpendCap>,
}

impl TurnState {
    /// État d'une routine, dans une conversation neuve.
    pub(super) fn routine(limits: SpendCap) -> Self {
        Self {
            routine: Some(limits),
            ..Self::default()
        }
    }

    /// Plafond de la routine, si c'en est une.
    pub(super) const fn routine_cap(&self) -> Option<SpendCap> {
        self.routine
    }

    /// Plafond de la tâche, si Claude en a montré le plan.
    pub(super) const fn task_cap(&self) -> Option<SpendCap> {
        self.task
    }

    /// Un plan suit maintenant le tour.
    pub(super) const fn follow_task(&mut self, cap: SpendCap) {
        self.task = Some(cap);
    }

    pub(super) const fn iterations(&self) -> usize {
        self.iterations
    }

    /// Ce qui relie un appel de ce tour à l'extérieur.
    pub(super) const fn link<'a>(
        &self,
        events: &'a UnboundedSender<TurnEvent>,
        cancel: &'a CancellationToken,
    ) -> TurnLink<'a> {
        TurnLink {
            events,
            cancel,
            cap: self.routine,
            task_cap: self.task,
            memory_source: MemorySource {
                writer: if self.routine.is_some() {
                    MemoryWriter::Routine
                } else {
                    MemoryWriter::Conversation
                },
                outside: self.outside,
            },
        }
    }

    /// État d'un tour qui commence dans une conversation qui a reçu `outside`.
    pub(super) fn starting(outside: OutsideContent) -> Self {
        Self {
            outside,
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
    pub(super) fn record_outside_content(&mut self, source: OutsideSource) {
        self.outside = self.outside.or(source.into());
    }

    pub(super) const fn outside(&self) -> OutsideContent {
        self.outside
    }

    /// Règles à appliquer à la suite de la conversation : après un contenu extérieur, le mode Libre ne
    /// dispense plus de demander (ADR-0018, D6). Une routine demande toujours, et n'a pas accès à
    /// l'écran, au clavier ni à la souris (ADR-0025).
    pub(super) fn guarded(&self, mut settings: TurnSettings) -> Rules {
        if self.outside.is_any() || self.routine.is_some() {
            settings.autonomy = Autonomy::Cautious;
        }
        if self.routine.is_some() {
            settings.capabilities = CLOSED
                .into_iter()
                .fold(settings.capabilities, CapabilitySet::without);
        }
        Rules {
            settings,
            read: self.outside,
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
                // Les outils dépensent aussi : les plafonds sont revérifiés après eux.
                if let Some((_, outcome)) = self.reached_cap(state).await? {
                    return Ok(outcome);
                }
                // Chaque requête coûte : le budget est revérifié avant chacune.
                let now = self.clock.now();
                check_budget(&self.store, now, self.settings().monthly_budget, events).await?;
            }
            let Some(message) = self.next_reply(conversation, events, cancel).await? else {
                return Ok(TurnOutcome::Cancelled);
            };
            state.last_context_tokens = context_tokens(&message.usage);
            let calls = match self.settle(conversation, message, state).await? {
                Step::Done(outcome) => return Ok(outcome),
                Step::Calls(calls) => calls,
            };
            if let Some((skip, outcome)) = self.reached_limit(state).await? {
                tracing::warn!(?outcome, "limite du tour atteinte");
                let answers = self.answer_at_limit(&calls, skip, state, events).await?;
                self.write_answers(conversation, answers).await?;
                return Ok(outcome);
            }
            state.iterations += 1;
            let series = self.answer_calls(&calls, state, events, cancel).await;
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
