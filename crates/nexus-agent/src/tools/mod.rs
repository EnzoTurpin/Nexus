//! Outils que Claude peut appeler, et leur registre (ADR-0009).
//!
//! Un outil déclare son risque et la capacité qu'il exerce : la politique de `nexus-core` en
//! déduit s'il s'exécute, demande une confirmation ou est refusé. Un appel refusé n'est pas
//! analysé ; sinon son entrée est validée avant la confirmation, pour que l'utilisateur confirme
//! ce qui sera vraiment exécuté.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::{MemorySource, OutsideContent, OutsideSource, ProfileStore};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::confirmation::{ConfirmationText, Confirmer};
use crate::error::AgentError;
use crate::events::TurnEvent;
use crate::settings::TurnSettings;
use crate::side::SideRequests;
use crate::store::SharedStore;

mod apps;
mod control;
mod files;
mod memory;
mod notes;
pub(crate) mod registry;
mod reminders;
mod screen;
mod tasks;
pub(crate) mod text;
mod web;

#[cfg(test)]
pub(crate) use apps::tests as test_launcher;
#[cfg(test)]
pub(crate) use files::tests as test_files;
#[cfg(test)]
pub(crate) use screen::tests as test_screen;

/// Futur renvoyé par un outil : mis en boîte pour que le trait reste utilisable en `dyn`.
pub(crate) type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Ce dont un appel a besoin pour préparer sa confirmation.
pub(crate) struct ToolContext {
    pub(crate) store: SharedStore,
    /// Instant où la confirmation se prépare ; l'exécution relit l'horloge.
    pub(crate) now: jiff::Timestamp,
    /// Réglages du profil, relus juste avant un envoi qui a pris du temps à préparer.
    pub(crate) settings: watch::Receiver<TurnSettings>,
    pub(crate) side: SideRequests,
    /// Pour un appel qui demande d'autres accords en route.
    pub(crate) confirmer: Arc<dyn Confirmer>,
    pub(crate) events: UnboundedSender<TurnEvent>,
    /// Provenance d'un souvenir écrit par cet appel (ADR-0027).
    pub(crate) memory_source: MemorySource,
}

/// Échec d'un outil. Le texte renvoyé à Claude est une constante : jamais le détail d'une erreur.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ToolError {
    /// L'entrée ne respecte pas le contrat de l'outil ; la raison est renvoyée à Claude.
    #[error("entrée invalide : {0}")]
    InvalidInput(&'static str),
    /// L'élément visé n'existe pas.
    #[error("élément introuvable")]
    NotFound,
    /// L'élément visé a changé depuis qu'il a été montré à l'utilisateur.
    #[error("élément modifié entre-temps")]
    Changed,
    /// Le profil interdit l'application visée dans ses réglages.
    #[error("application bloquée par le profil")]
    Blocked,
    /// NEXUS ne traite pas cet élément ; la raison est renvoyée à Claude.
    #[error("demande refusée : {0}")]
    Refused(&'static str),
    /// L'utilisateur a refusé l'autorisation que le système lui demandait.
    #[error("autorisation du système refusée")]
    Declined,
    /// L'arrêt d'urgence est arrivé avant l'effet : rien n'a été fait.
    #[error("action annulée")]
    Cancelled,
    /// L'outil a échoué pour une raison système.
    #[error("échec de l'outil")]
    Failed(#[from] AgentError),
}

impl ToolError {
    /// Texte du résultat d'erreur renvoyé à Claude.
    pub(crate) fn message_for_model(&self) -> String {
        match self {
            Self::InvalidInput(reason) => format!("Entrée invalide : {reason}"),
            Self::NotFound => "Élément introuvable.".to_owned(),
            Self::Changed => {
                "L'élément a été modifié entre-temps : relis-le avant de réessayer.".to_owned()
            }
            Self::Blocked => {
                "Le profil bloque cette application dans ses réglages. Dis-le à l'utilisateur, sans \
                 chercher une autre façon de l'ouvrir."
                    .to_owned()
            }
            Self::Refused(reason) => (*reason).to_owned(),
            Self::Declined => {
                "L'utilisateur a refusé l'autorisation demandée par Windows ; ne relance pas \
                 l'action sans nouvelle demande."
                    .to_owned()
            }
            Self::Cancelled => "Action annulée : rien n'a été fait.".to_owned(),
            Self::Failed(_) => "L'outil a échoué. Réessaie plus tard.".to_owned(),
        }
    }
}

/// Outil appelable par Claude.
pub(crate) trait Tool: Send + Sync {
    /// Nom envoyé à l'API, unique dans le registre.
    fn name(&self) -> &'static str;
    /// Description destinée à Claude.
    fn description(&self) -> &'static str;
    /// Schéma JSON de l'entrée, compatible avec `strict: true`.
    fn input_schema(&self) -> Value;
    fn risk(&self) -> RiskLevel;
    fn capability(&self) -> Capability;
    /// Valide l'entrée et prépare l'appel, sans rien exécuter.
    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError>;
    /// Nombre maximal d'exécutions dans un tour, s'il y en a un ; échecs compris pour un outil qui agit
    /// ou envoie un texte hors de la base.
    fn per_turn_limit(&self) -> Option<usize> {
        None
    }
    /// Origine du résultat s'il contient un texte écrit par n'importe qui : le reste de la
    /// conversation demande alors un accord avant toute action, même en mode Libre (ADR-0018, D6).
    fn outside_source(&self) -> Option<OutsideSource> {
        None
    }
    /// Vrai si l'appel envoie quelque chose à l'extérieur dès sa lecture : le journal note l'intention
    /// avant l'envoi (ADR-0019, D8).
    fn sends_out(&self) -> bool {
        false
    }
    /// Vrai si l'appel demande un accord, même en mode Libre, dans une conversation qui a reçu `read`
    /// (ADR-0019, D3 ; ADR-0022, D5).
    fn confirms_after(&self, _read: OutsideContent) -> bool {
        false
    }
    /// Vrai si une exécution réussie change les rappels en attente : la session recopie alors
    /// l'index commun sans attendre la fin du tour.
    fn touches_alarms(&self) -> bool {
        false
    }
}

/// Appel validé, prêt à être confirmé puis exécuté.
pub(crate) trait PreparedCall: Send + Sync {
    /// Texte montré à l'utilisateur quand l'appel demande sa confirmation. L'appel peut
    /// retenir ce qu'il a montré, pour ne s'exécuter que si rien n'a changé depuis.
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>>;
    /// Vérifie ce qui peut l'être avant qu'un texte parte à l'extérieur : un refus ici laisse l'appel « non
    /// exécuté », car rien n'est parti.
    fn check<'a>(&'a self, _context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async { Ok(()) })
    }
    /// Lit ce qui vient d'ailleurs que de la base, sans effet, avant `outside` et `execute` : la
    /// base n'est pas verrouillée pendant ce temps. Un échec laisse l'appel « non exécuté ».
    fn gather<'a>(&'a mut self, _context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async { Ok(()) })
    }
    /// Effet de l'appel hors de la base, s'il en a un, fait avant `execute`. Son intention est
    /// déjà consignée quand le futur est attendu. L'arrêt d'urgence abandonne le futur : un effet
    /// lancé sur un autre fil relit `cancel` juste avant d'agir.
    fn outside<'a>(
        &'a self,
        _cancel: &'a CancellationToken,
    ) -> Option<BoxFuture<'a, Result<(), ToolError>>> {
        None
    }
    /// Vrai si l'arrêt d'urgence attend la fin de l'effet au lieu de l'abandonner : le journal
    /// donne alors la vraie issue. L'effet doit relire `cancel` et être court.
    fn settles(&self) -> bool {
        false
    }
    /// Exécute l'appel dans la transaction de son entrée d'audit et rend le texte renvoyé à
    /// Claude. Il ne doit pas ouvrir de transaction. Un échec n'annule que les effets sur la base :
    /// tout autre effet passe par `outside`.
    fn execute(
        self: Box<Self>,
        store: &mut ProfileStore,
        now: Timestamp,
    ) -> Result<String, ToolError>;
}

/// Erreur d'outil pour une erreur du stockage : un élément absent, ou modifié depuis qu'il a été
/// montré, est une erreur métier.
fn storage_error(error: nexus_storage::StorageError) -> ToolError {
    use nexus_storage::StorageError as E;
    match error {
        E::MemoryNotFound | E::NoteNotFound | E::TaskNotFound | E::ReminderNotFound => {
            ToolError::NotFound
        }
        E::MemoryChanged | E::NoteChanged | E::TaskChanged | E::ReminderChanged => {
            ToolError::Changed
        }
        E::TooManyReminders => ToolError::InvalidInput("100 rappels sont déjà en attente"),
        E::EmptyMemory | E::EmptyNote | E::EmptyTask | E::EmptyReminder => {
            ToolError::InvalidInput("le texte est vide")
        }
        other => ToolError::Failed(AgentError::Storage(other)),
    }
}

/// Erreur d'outil pour une lecture faite par l'agent, hors transaction.
fn agent_error(error: AgentError) -> ToolError {
    match error {
        AgentError::Storage(error) => storage_error(error),
        other => ToolError::Failed(other),
    }
}

const NO_BUDGET: &str = "Le budget est épuisé : rien n'a été envoyé.";

/// Erreur d'outil pour une requête à part qui n'a pas abouti.
fn sending_error(error: AgentError) -> ToolError {
    match error {
        AgentError::BudgetExhausted => ToolError::Refused(NO_BUDGET),
        other => ToolError::Failed(other),
    }
}

/// Entrée typée d'un outil ; tout champ inconnu la rend invalide.
fn parse<T: DeserializeOwned>(input: &Value) -> Result<T, ToolError> {
    T::deserialize(input)
        .map_err(|_| ToolError::InvalidInput("l'entrée ne respecte pas le schéma de l'outil"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_give_reason_to_model_when_input_invalid() {
        // Arrange
        let error = ToolError::InvalidInput("le contenu est vide");

        // Act
        let message = error.message_for_model();

        // Assert
        assert_eq!(message, "Entrée invalide : le contenu est vide");
    }

    #[test]
    fn should_hide_system_detail_from_model_when_tool_failed() {
        // Arrange
        let error = ToolError::Failed(AgentError::StoreUnavailable);

        // Act
        let message = error.message_for_model();

        // Assert
        assert_eq!(message, "L'outil a échoué. Réessaie plus tard.");
    }
}
