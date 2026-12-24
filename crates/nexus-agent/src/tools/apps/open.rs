//! Ouvrir une application, sans fichier, adresse ni argument.

use std::sync::Arc;

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::ProfileStore;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{
    ListedApp, Listing, MAX_NAME_CHARS, TOO_LONG, checked_text, folded, launch_error, listing,
    parse,
};
use crate::applications::{AppLauncher, OpenableApp};
use crate::confirmation::ConfirmationText;
use crate::error::AgentError;
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

/// Tentatives d'ouverture par message : assez pour une routine, trop peu pour noyer le PC.
const MAX_OPENED_PER_TURN: usize = 5;

const AMBIGUOUS: &str = "plusieurs applications portent ce nom ; cherche-les, puis donne le \
     libellé complet rendu par la recherche, par exemple « Outlook (OUTLOOK.EXE) »";

pub(super) struct OpenApplication(pub(super) Arc<dyn AppLauncher>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    name: String,
}

struct Open {
    launcher: Arc<dyn AppLauncher>,
    name: String,
    /// Application montrée à l'utilisateur : seule celle-ci peut s'ouvrir après son accord.
    shown: Option<OpenableApp>,
    /// Application relue après l'accord, à lancer.
    target: Option<OpenableApp>,
}

impl Tool for OpenApplication {
    fn name(&self) -> &'static str {
        "open_application"
    }

    fn description(&self) -> &'static str {
        "Ouvre une application ou un jeu installé sur le PC, comme un clic dans le menu Démarrer. \
         Donne le nom de l'application, sans fichier, adresse ni option : NEXUS ne sait pas les \
         transmettre. À utiliser seulement quand l'utilisateur demande d'ouvrir ou de lancer \
         quelque chose. NEXUS ne peut pas fermer l'application ; pour y cliquer ou y \
         écrire, il y a use_application. Au plus \
         5 ouvertures par message."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "Nom de l'application, par exemple « Steam »."
                }
            },
            "required": ["name"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Reversible
    }

    fn capability(&self) -> Capability {
        Capability::Applications
    }

    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_OPENED_PER_TURN)
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        Ok(Box::new(Open {
            launcher: Arc::clone(&self.0),
            name: checked_text(&input.name, MAX_NAME_CHARS, TOO_LONG)?,
            shown: None,
            target: None,
        }))
    }
}

impl Open {
    /// Relit les applications et retrouve celle qui porte le nom demandé.
    async fn find(&self, context: &ToolContext) -> Result<ListedApp, ToolError> {
        find_in(listing(&self.launcher, context).await?, &folded(&self.name))
    }

    async fn launch(&self, cancel: &CancellationToken) -> Result<(), ToolError> {
        let app = self.target.clone().ok_or(ToolError::NotFound)?;
        let launcher = Arc::clone(&self.launcher);
        let cancel = cancel.clone();
        // Hors du verrou de la base : Windows peut attendre une autorisation de l'utilisateur.
        tokio::task::spawn_blocking(move || launcher.open(&app, &cancel))
            .await
            .map_err(|_| ToolError::Failed(AgentError::Applications))?
            .map_err(launch_error)
    }
}

/// Application ouvrable de nom `name` ; si elle n'existe que parmi les bloquées, le dit.
fn find_in(listing: Listing, name: &str) -> Result<ListedApp, ToolError> {
    match pick(listing.allowed, name) {
        Err(ToolError::NotFound) => match pick(listing.blocked, name) {
            Err(ToolError::NotFound) => Err(ToolError::NotFound),
            _ => Err(ToolError::Blocked),
        },
        found => found,
    }
}

/// Application de libellé `name`, sinon la seule qui porte ce nom.
pub(in crate::tools) fn pick(apps: Vec<ListedApp>, name: &str) -> Result<ListedApp, ToolError> {
    let mut named = Vec::new();
    for listed in apps {
        if folded(&listed.label) == name {
            return Ok(listed);
        }
        if folded(&listed.app.name) == name {
            named.push(listed);
        }
    }
    if named.len() > 1 {
        return Err(ToolError::InvalidInput(AMBIGUOUS));
    }
    named.pop().ok_or(ToolError::NotFound)
}

impl PreparedCall for Open {
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let ListedApp { app, label } = self.find(context).await?;
            self.shown = Some(app);
            Ok(ConfirmationText {
                action: "tools.apps.open",
                detail: label,
                place: None,
                replaced: None,
            })
        })
    }

    /// L'accord a pu durer : l'application ne s'ouvre que si elle est restée telle que montrée, et
    /// n'a pas été bloquée entre-temps.
    fn gather<'a>(&'a mut self, context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async move {
            let app = self.find(context).await?.app;
            if self.shown.as_ref().is_some_and(|shown| *shown != app) {
                return Err(ToolError::Changed);
            }
            self.target = Some(app);
            Ok(())
        })
    }

    fn outside<'a>(
        &'a self,
        cancel: &'a CancellationToken,
    ) -> Option<BoxFuture<'a, Result<(), ToolError>>> {
        Some(Box::pin(self.launch(cancel)))
    }

    /// L'application est déjà lancée : il ne reste qu'à le dire à Claude.
    fn execute(
        self: Box<Self>,
        _store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        Ok(
            "Windows a reçu la demande d'ouverture. L'application s'affiche dans un instant."
                .to_owned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::listed;
    use super::super::tests::app;
    use super::*;
    use crate::applications::LaunchError;

    #[test]
    fn should_stay_a_cancellation_when_launcher_was_stopped() {
        // Act
        let error = launch_error(LaunchError::Cancelled);

        // Assert
        assert!(matches!(error, ToolError::Cancelled));
    }

    #[test]
    fn should_pick_app_when_name_matches_without_case() {
        // Act
        let picked = pick(listed(vec![app("steam", "Steam")]), &folded("STEAM"));

        // Assert
        assert!(picked.is_ok_and(|found| found.app.id == "steam"));
    }

    #[test]
    fn should_refuse_name_when_two_apps_share_it() {
        // Arrange
        let apps = vec![app("olk", "Outlook"), app("outlook", "Outlook")];

        // Act
        let picked = pick(listed(apps), &folded("Outlook"));

        // Assert
        assert!(matches!(picked, Err(ToolError::InvalidInput(AMBIGUOUS))));
    }

    #[test]
    fn should_pick_app_when_program_settles_shared_name() {
        // Arrange
        let apps = vec![app("olk", "Outlook"), app("outlook", "Outlook")];

        // Act
        let picked = pick(listed(apps), &folded("Outlook (outlook.exe)"));

        // Assert
        assert!(picked.is_ok_and(|found| found.app.id == "outlook"));
    }

    #[test]
    fn should_find_nothing_when_name_is_only_part_of_app_name() {
        // Act
        let picked = pick(listed(vec![app("steam", "Steam")]), &folded("Stea"));

        // Assert
        assert!(matches!(picked, Err(ToolError::NotFound)));
    }

    #[test]
    fn should_say_app_is_blocked_when_profile_blocks_it() {
        // Arrange
        let listing = Listing {
            allowed: vec![],
            blocked: listed(vec![app("steam", "Steam")]),
        };

        // Act
        let found = find_in(listing, &folded("Steam"));

        // Assert
        assert!(matches!(found, Err(ToolError::Blocked)));
    }

    #[test]
    fn should_open_allowed_app_when_blocked_one_shares_its_name() {
        // Arrange
        let listing = Listing {
            allowed: listed(vec![app("olk", "Outlook")]),
            blocked: listed(vec![app("outlook", "Outlook")]),
        };

        // Act
        let found = find_in(listing, &folded("Outlook"));

        // Assert
        assert!(found.is_ok_and(|found| found.app.id == "olk"));
    }

    #[test]
    fn should_pick_numbered_app_when_labels_would_be_identical() {
        // Arrange
        let mut second = app("jeu", "Jeu");
        second.id = "autre".to_owned();

        // Act
        let picked = pick(
            listed(vec![app("jeu", "Jeu"), second]),
            &folded("Jeu (jeu.exe) n° 2"),
        );

        // Assert
        assert!(picked.is_ok_and(|found| found.app.id == "autre"));
    }
}
