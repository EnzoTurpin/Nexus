//! Événements et issue d'un tour, transmis à l'interface.

use std::fmt;

use tokio::sync::mpsc::UnboundedSender;

use crate::plan::PlanStep;

/// Événement émis pendant un tour.
#[derive(Clone, PartialEq, Eq)]
pub enum TurnEvent {
    /// Le message de l'utilisateur est enregistré : un échec qui suit ne le perd plus.
    MessageStored,
    /// Morceau de texte de la réponse, dans l'ordre d'arrivée.
    TextDelta(String),
    /// Le seuil d'alerte du budget mensuel est atteint, pour la première fois ce mois-ci.
    BudgetAlert,
    /// Un outil, nommé par le registre, commence son exécution.
    ToolCall(&'static str),
    /// NEXUS fait un geste dans une application (ADR-0023).
    Acting {
        application: String,
        /// `click`, `scroll`, `press` ou `write`.
        gesture: &'static str,
    },
    /// Plan de la demande, complet à chaque mise à jour (ADR-0026).
    Plan(Vec<PlanStep>),
    /// La réponse est finie et enregistrée ; NEXUS résume maintenant la conversation, ce qui
    /// peut prendre une minute avant que `send` ne rende la main.
    Compacting,
    /// La conversation est archivée et la suite repart d'une conversation neuve, pour la raison
    /// donnée.
    ConversationRestarted(RestartReason),
    /// Un rappel vient d'être programmé ou annulé : la session recopie aussitôt l'index commun
    /// des échéances (ADR-0016, D4). Jamais transmis à l'interface.
    AlarmsChanged,
}

/// Raison pour laquelle NEXUS a archivé la conversation et en a ouvert une neuve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartReason {
    /// NEXUS n'a pas pu résumer la conversation trois fois de suite.
    CompactionFailed,
    /// L'historique enregistré ne se relit plus : il ne peut pas être renvoyé à l'API.
    HistoryUnreadable,
}

impl fmt::Debug for TurnEvent {
    // Le texte d'une réponse ne doit pas finir dans un journal (CLAUDE.md).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MessageStored => formatter.write_str("MessageStored"),
            Self::TextDelta(_) => formatter.write_str("TextDelta(..)"),
            Self::BudgetAlert => formatter.write_str("BudgetAlert"),
            Self::ToolCall(tool) => write!(formatter, "ToolCall({tool})"),
            Self::Acting { gesture, .. } => write!(formatter, "Acting({gesture})"),
            Self::Plan(steps) => write!(formatter, "Plan({})", steps.len()),
            Self::Compacting => formatter.write_str("Compacting"),
            Self::ConversationRestarted(reason) => {
                write!(formatter, "ConversationRestarted({reason:?})")
            }
            Self::AlarmsChanged => formatter.write_str("AlarmsChanged"),
        }
    }
}

/// Issue d'un tour terminé sans erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOutcome {
    /// Claude a répondu ; sa réponse est enregistrée.
    Completed,
    /// La réponse a atteint sa longueur maximale ; sa partie reçue est enregistrée.
    Truncated,
    /// Claude a refusé de répondre, même après le repli de modèle. Sa réponse n'est pas
    /// enregistrée et la conversation est archivée : le tour suivant en ouvre une nouvelle.
    Refused,
    /// L'utilisateur a interrompu la réponse ou l'attente d'une confirmation : la réponse en
    /// cours n'est pas enregistrée (ADR-0004), son coût estimé l'est.
    Cancelled,
    /// Claude a appelé des outils trop de fois dans ce tour : les derniers appels ne sont pas
    /// exécutés et le tour s'arrête sans réponse finale.
    ToolLimitReached,
    /// La tâche suivie par un plan a dépensé son plafond : la personne peut la faire continuer.
    TaskCapReached,
    /// La routine a dépensé son plafond : ce qu'elle a déjà répondu est gardé.
    RoutineCapReached,
    /// Claude a refusé la routine ; la conversation du profil continue.
    RoutineRefused,
}

/// Transmet `event` à l'interface, si elle écoute encore.
pub(crate) fn emit(events: &UnboundedSender<TurnEvent>, event: TurnEvent) {
    if events.send(event).is_err() {
        tracing::debug!("plus personne n'écoute les événements du tour");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_text_when_text_delta_debug_printed() {
        // Arrange
        let event = TurnEvent::TextDelta("secret de famille".to_owned());

        // Act
        let printed = format!("{event:?}");

        // Assert
        assert_eq!(printed, "TextDelta(..)");
    }

    #[test]
    fn should_not_fail_when_receiver_is_closed() {
        // Arrange
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        drop(receiver);

        // Act
        emit(&sender, TurnEvent::BudgetAlert);

        // Assert
        assert!(sender.is_closed());
    }
}
