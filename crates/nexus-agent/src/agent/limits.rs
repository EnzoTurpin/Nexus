//! Bornes d'un tour : nombre de séries d'appels, et dépense d'une tâche suivie ou d'une routine
//! (ADR-0025, ADR-0026).

use anthropic::types::beta::messages::{BetaToolResultBlockParam, BetaToolUseBlock};
use nexus_core::MicroUsd;
use tokio::sync::mpsc::UnboundedSender;

use super::Agent;
use super::turn::TurnState;
use super::unexecuted::{Answers, Skip};
use crate::budget::{cap_from_now, is_spent};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome, emit};
use crate::plan::{PLAN_TOOL, read_plan};

/// Nombre maximal de séries d'appels d'outil dans un tour : borne le coût d'un tour qui boucle.
pub(super) const MAX_TOOL_ITERATIONS: usize = 10;
/// Le même, pour une tâche dont la personne voit le plan.
pub(super) const MAX_PLANNED_ITERATIONS: usize = 30;
/// Dépense d'une tâche suivie par un plan avant de rendre la main : 0,50 $.
const TASK_CAP: MicroUsd = MicroUsd::from_micros(500_000);

impl Agent {
    /// Montre le plan à l'utilisateur et l'accepte, ou dit à Claude ce qui ne va pas.
    pub(super) async fn follow_plan(
        &self,
        call: &BetaToolUseBlock,
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
    ) -> Result<BetaToolResultBlockParam, AgentError> {
        let steps = match read_plan(&call.input) {
            Ok(steps) => steps,
            Err(error) => return Ok(call.error_result(error.message_for_model())),
        };
        // La dépense se compte depuis le premier plan : le réécrire ne remet rien à zéro.
        if state.task_cap().is_none() {
            state.follow_task(cap_from_now(&self.store, TASK_CAP).await?);
        }
        emit(events, TurnEvent::Plan(steps));
        Ok(call.result("Plan affiché."))
    }

    /// Réponses aux appels de la dernière série, qu'une limite laisse sans exécution. Le plan, sans
    /// effet, est encore montré : il dit où la tâche s'arrête.
    pub(super) async fn answer_at_limit(
        &self,
        calls: &[BetaToolUseBlock],
        skip: Skip,
        state: &mut TurnState,
        events: &UnboundedSender<TurnEvent>,
    ) -> Result<Answers, AgentError> {
        let rules = state.guarded(self.settings());
        let mut answers = Answers::default();
        for call in calls {
            if call.name == PLAN_TOOL {
                answers
                    .results
                    .push(self.follow_plan(call, state, events).await?);
            } else {
                answers.extend(self.unexecuted(std::slice::from_ref(call), skip, &rules));
            }
        }
        Ok(answers)
    }

    /// Plafond de dépense atteint, s'il y en a un.
    pub(super) async fn reached_cap(
        &self,
        state: &TurnState,
    ) -> Result<Option<(Skip, TurnOutcome)>, AgentError> {
        if is_spent(&self.store, state.routine_cap()).await? {
            return Ok(Some((Skip::RoutineCap, TurnOutcome::RoutineCapReached)));
        }
        let is_task_spent = is_spent(&self.store, state.task_cap()).await?;
        Ok(is_task_spent.then_some((Skip::TaskCap, TurnOutcome::TaskCapReached)))
    }

    /// Ce qui arrête le tour avant les prochains appels, s'il y a lieu.
    pub(super) async fn reached_limit(
        &self,
        state: &TurnState,
    ) -> Result<Option<(Skip, TurnOutcome)>, AgentError> {
        if let Some(reached) = self.reached_cap(state).await? {
            return Ok(Some(reached));
        }
        let most = if state.task_cap().is_some() {
            MAX_PLANNED_ITERATIONS
        } else {
            MAX_TOOL_ITERATIONS
        };
        let is_last = state.iterations() >= most;
        Ok(is_last.then_some((Skip::ToolLimit, TurnOutcome::ToolLimitReached)))
    }
}
