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
use crate::budget::{cap_from_now, check_budget};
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

/// Réponse gardée quand Claude n'a rien écrit.
const NO_REPLY: &str = "Routine terminée, sans réponse.";

/// Routine à exécuter.
#[derive(Clone, PartialEq, Eq)]
pub struct RoutineRequest {
    pub text: String,
    /// Dépense au-delà de laquelle NEXUS s'arrête.
    pub cap: MicroUsd,
}

impl Agent {
    /// Exécute une routine. Le plafond est vérifié avant chaque requête : une seule peut le dépasser.
    /// Une fin anormale est écrite dans la conversation : personne ne regardait.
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
        // Les outils gardent leurs adresses web dans la conversation du profil : elle doit exister.
        let main = self.open_and_repair(now, events).await?;
        let routine = self.open_routine(&request.text, now).await?;
        let mut state = TurnState::routine(cap_from_now(&self.store, request.cap).await?);
        let budget = self.settings().monthly_budget;
        let ended = match check_budget(&self.store, now, budget, events).await {
            Ok(()) => self.run_turn(routine, &mut state, events, cancel).await,
            Err(error) => Err(error),
        };
        let ending = ending(&ended);
        self.close_routine(main, routine, copy_of(request, ending, &state), now)
            .await?;
        emit(events, TurnEvent::MessageStored);
        if let Some(ending) = ending {
            emit(events, TurnEvent::TextDelta(format!("\n\n{ending}")));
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
    /// marque des contenus extérieurs lus.
    async fn close_routine(
        &self,
        main: ConversationId,
        routine: ConversationId,
        copy: RoutineCopy,
        started: Timestamp,
    ) -> Result<(), AgentError> {
        let question = encode(&BetaMessageParam::user(copy.question))?;
        let date = encode(&date_message(started))?;
        let now = self.clock.now();
        self.store
            .run(move |store| {
                let mut replies = store.assistant_texts(routine)?;
                store.close_routine_conversation(routine, now)?;
                replies.extend(copy.ending.map(str::to_owned));
                if replies.is_empty() {
                    replies.push(NO_REPLY.to_owned());
                }
                let reply = encode(&BetaMessageParam::assistant(replies.join("\n\n")))?;
                store.mark_outside_content(main, copy.outside, now)?;
                store.append_messages(main, &[question, date, reply], now)?;
                Ok::<_, AgentError>(())
            })
            .await
    }
}

/// Ce que la conversation du profil garde d'une routine, en plus de ses réponses.
struct RoutineCopy {
    question: String,
    ending: Option<&'static str>,
    outside: OutsideContent,
}

fn copy_of(
    request: &RoutineRequest,
    ending: Option<&'static str>,
    state: &TurnState,
) -> RoutineCopy {
    RoutineCopy {
        question: format!("Routine : {}", request.text),
        ending,
        outside: state.outside(),
    }
}

/// Phrase qui dit pourquoi la routine n'est pas allée au bout ; aucune si elle a fini.
const fn ending(ended: &Result<TurnOutcome, AgentError>) -> Option<&'static str> {
    Some(match ended {
        Ok(TurnOutcome::Completed) => return None,
        Ok(TurnOutcome::RoutineCapReached) => {
            "Routine arrêtée : son plafond de dépense est atteint."
        }
        Ok(TurnOutcome::TaskCapReached) => {
            "Routine arrêtée : une demande en plusieurs étapes s'arrête à 0,50 $."
        }
        Ok(TurnOutcome::ToolLimitReached) => "Routine arrêtée : elle demandait trop d'actions.",
        Ok(TurnOutcome::Truncated) => "Réponse coupée : elle était trop longue.",
        Ok(TurnOutcome::Refused | TurnOutcome::RoutineRefused) => "Claude a refusé cette routine.",
        Ok(TurnOutcome::Cancelled) => "Routine arrêtée avant la fin.",
        Err(AgentError::BudgetExhausted) => "Routine arrêtée : le budget du mois est épuisé.",
        Err(_) => "Routine interrompue par une erreur.",
    })
}
