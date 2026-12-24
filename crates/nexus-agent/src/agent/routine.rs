//! Exécution d'une routine (ADR-0025) : une demande à heure fixe, sans personne devant l'écran.
//!
//! Elle se mène dans une conversation à part, vide au départ : relire toute la conversation du profil
//! coûterait à chaque fois. Sa réponse est ensuite recopiée dans celle du profil, pour en parler.

use anthropic::types::beta::messages::BetaMessageParam;
use jiff::Timestamp;
use nexus_core::{Capability, MicroUsd};
use nexus_storage::{ConversationId, OutsideContent};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::turn::TurnState;
use crate::budget::check_budget;
use crate::configuration::current_configuration;
use crate::date_message::{date_message, date_text};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome, emit};
use crate::history::encode;

/// Ce qu'une routine n'a jamais : personne ne regarde ce qu'elle voit ou touche.
pub(super) const CLOSED: [Capability; 2] = [Capability::Screen, Capability::Input];

/// Refus d'un outil fermé aux routines.
pub(super) const CLOSED_MESSAGE: &str = "Action refusée : une routine n'a accès ni à l'écran, ni au \
clavier, ni à la souris. Fais sans, et dis ce qui manque.";

const RULES: &str = "Ce message est une routine : il part tout seul à heure fixe, et la personne lira \
ta réponse plus tard. Va au bout sans poser de question, sois bref, et n'agis que si la routine le \
demande.";

/// Routine à exécuter.
#[derive(Clone, PartialEq, Eq)]
pub struct RoutineRequest {
    pub text: String,
    /// Dépense au-delà de laquelle NEXUS s'arrête.
    pub cap: MicroUsd,
}

/// Limites d'une routine en cours.
#[derive(Debug, Clone, Copy)]
pub(super) struct RoutineLimits {
    pub(super) cap: MicroUsd,
    pub(super) since: Timestamp,
}

impl Agent {
    /// Exécute une routine. Le plafond est vérifié après chaque réponse : la dernière peut le
    /// dépasser.
    ///
    /// # Errors
    ///
    /// Celles de [`Agent::send`]. Ce que la routine a déjà répondu est gardé.
    pub async fn run_routine(
        &mut self,
        request: &RoutineRequest,
        events: &UnboundedSender<TurnEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnOutcome, AgentError> {
        let now = self.clock.now();
        check_budget(&self.store, now, self.settings().monthly_budget, events).await?;
        // Les outils gardent leurs adresses web dans la conversation du profil : elle doit exister.
        let main = self.open_and_repair(now, events).await?;
        let routine = self.open_routine(&request.text, now).await?;
        let mut state = TurnState::routine(RoutineLimits {
            cap: request.cap,
            since: now,
        });
        let ended = self.run_turn(routine, &mut state, events, cancel).await;
        let copied = self
            .close_routine(main, routine, &request.text, state.outside(), now)
            .await;
        if copied? {
            emit(events, TurnEvent::MessageStored);
        }
        Ok(match ended? {
            // La conversation du profil, elle, n'est pas archivée.
            TurnOutcome::Refused => TurnOutcome::RoutineRefused,
            outcome => outcome,
        })
    }

    async fn open_routine(&self, text: &str, now: Timestamp) -> Result<ConversationId, AgentError> {
        let opening = [
            encode(&BetaMessageParam::user(text))?,
            encode(&BetaMessageParam::system(format!(
                "{} {RULES}",
                date_text(now)
            )))?,
        ];
        let configuration = current_configuration(&self.tools);
        self.store
            .run(move |store| {
                let routine = store.open_routine_conversation(&configuration, now)?;
                store.append_messages(routine, &opening, now)?;
                Ok::<_, AgentError>(routine)
            })
            .await
    }

    /// Archive la conversation de la routine et recopie sa réponse dans celle du profil, avec la
    /// marque des contenus extérieurs lus. Rend faux s'il n'y a rien à recopier.
    async fn close_routine(
        &self,
        main: ConversationId,
        routine: ConversationId,
        text: &str,
        outside: OutsideContent,
        started: Timestamp,
    ) -> Result<bool, AgentError> {
        let question = [
            encode(&BetaMessageParam::user(format!("Routine : {text}")))?,
            encode(&date_message(started))?,
        ];
        let now = self.clock.now();
        self.store
            .run(move |store| {
                let replies = store.assistant_texts(routine)?;
                store.close_routine_conversation(routine, now)?;
                if replies.is_empty() {
                    return Ok::<_, AgentError>(false);
                }
                let [user, date] = question;
                let reply = encode(&BetaMessageParam::assistant(replies.join("\n\n")))?;
                store.mark_outside_content(main, outside, now)?;
                store.append_messages(main, &[user, date, reply], now)?;
                Ok(true)
            })
            .await
    }

    /// Vrai si la routine en cours a atteint son plafond ; toujours faux hors d'une routine.
    pub(super) async fn is_routine_spent(&self, state: &TurnState) -> Result<bool, AgentError> {
        let Some(RoutineLimits { cap, since }) = state.limits() else {
            return Ok(false);
        };
        let spent = self
            .store
            .run(move |store| store.spend_since(since))
            .await?;
        Ok(spent >= cap)
    }
}
