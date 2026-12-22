//! Outils des applications (ADR-0017) : en chercher une, l'ouvrir. Les applications bloquées par
//! le profil sont relues à chaque appel.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::text::checked_text;
use super::{Tool, ToolContext, ToolError, agent_error, parse};
use crate::applications::{AppLauncher, LaunchError, OpenableApp};
use crate::error::AgentError;

mod open;
mod search;

/// Longueur maximale d'un nom ou d'une recherche, en caractères.
const MAX_NAME_CHARS: usize = 200;
const TOO_LONG: &str = "le nom dépasse 200 caractères";

/// Outils des applications, à enregistrer dans le registre.
pub(crate) fn app_tools(launcher: &Arc<dyn AppLauncher>) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(search::SearchApplications(Arc::clone(launcher))),
        Box::new(open::OpenApplication(Arc::clone(launcher))),
    ]
}

fn launch_error(error: LaunchError) -> ToolError {
    match error {
        LaunchError::NotFound => ToolError::NotFound,
        LaunchError::Declined => ToolError::Declined,
        LaunchError::Cancelled | LaunchError::Unavailable => {
            ToolError::Failed(AgentError::Applications)
        }
    }
}

/// Application que le profil peut ouvrir, avec son libellé.
struct ListedApp {
    app: OpenableApp,
    /// Nom et ce qu'il ouvre, unique dans la liste : c'est lui que l'utilisateur confirme.
    label: String,
}

/// Applications proposées par le système, selon ce que le profil en fait.
struct Listing {
    allowed: Vec<ListedApp>,
    /// Bloquées : elles servent seulement à dire pourquoi une demande est refusée.
    blocked: Vec<ListedApp>,
}

/// Applications proposées. La liste du système se lit hors du verrou de la base.
async fn listing(
    launcher: &Arc<dyn AppLauncher>,
    context: &ToolContext,
) -> Result<Listing, ToolError> {
    let blocked = context.store.run(|store| store.blocked_apps()).await;
    let blocked_ids: BTreeSet<String> = blocked
        .map_err(agent_error)?
        .into_iter()
        .map(|app| app.id)
        .collect();
    let launcher = Arc::clone(launcher);
    let apps = tokio::task::spawn_blocking(move || launcher.openable())
        .await
        .map_err(|_| ToolError::Failed(AgentError::Applications))?
        .map_err(launch_error)?;
    let (blocked, allowed) = listed(apps)
        .into_iter()
        .partition(|listed| blocked_ids.contains(&listed.app.id));
    Ok(Listing { allowed, blocked })
}

/// Donne à chaque application un libellé unique : deux entrées identiques sont numérotées.
fn listed(apps: Vec<OpenableApp>) -> Vec<ListedApp> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    apps.into_iter()
        .map(|app| {
            let base = format!("{} ({})", app.name, app.opens);
            let count = seen.entry(folded(&base)).or_default();
            *count += 1;
            let label = if *count == 1 {
                base
            } else {
                format!("{base} n° {count}")
            };
            ListedApp { app, label }
        })
        .collect()
}

/// Texte comparé sans tenir compte de la casse, des accents français ni de la forme de
/// l'apostrophe : « Outil Capture d’écran » se retrouve en tapant « capture d'ecran ».
fn folded(text: &str) -> String {
    text.trim().to_lowercase().chars().map(fold).collect()
}

const fn fold(character: char) -> char {
    match character {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ñ' => 'n',
        '\u{2019}' => '\'',
        other => other,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use nexus_core::{Capability, RiskLevel};
    use tokio_util::sync::CancellationToken;

    use super::*;

    /// Lanceur qui garde les identifiants ouverts et rend toujours `result`.
    pub(crate) struct FakeLauncher {
        apps: Vec<OpenableApp>,
        result: Result<(), LaunchError>,
        opened: Mutex<Vec<String>>,
    }

    impl FakeLauncher {
        pub(crate) fn with(apps: Vec<OpenableApp>, result: Result<(), LaunchError>) -> Arc<Self> {
            Arc::new(Self {
                apps,
                result,
                opened: Mutex::new(Vec::new()),
            })
        }

        pub(crate) fn opened(&self) -> Vec<String> {
            self.opened.lock().expect("verrou libre").clone()
        }
    }

    impl AppLauncher for FakeLauncher {
        fn openable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
            Ok(self.apps.clone())
        }

        fn open(&self, app: &OpenableApp, cancel: &CancellationToken) -> Result<(), LaunchError> {
            if cancel.is_cancelled() {
                return Err(LaunchError::Cancelled);
            }
            self.result?;
            self.opened
                .lock()
                .expect("verrou libre")
                .push(app.id.clone());
            Ok(())
        }
    }

    pub(crate) fn app(id: &str, name: &str) -> OpenableApp {
        OpenableApp {
            id: id.to_owned(),
            name: name.to_owned(),
            opens: format!("{id}.exe"),
        }
    }

    #[test]
    fn should_declare_opening_reversible_when_registered() {
        // Arrange
        let launcher: Arc<dyn AppLauncher> = FakeLauncher::with(Vec::new(), Ok(()));

        // Act
        let declared: Vec<_> = app_tools(&launcher)
            .iter()
            .map(|tool| (tool.name(), tool.risk(), tool.capability()))
            .collect();

        // Assert
        assert_eq!(
            declared,
            [
                (
                    "search_applications",
                    RiskLevel::Read,
                    Capability::Applications
                ),
                (
                    "open_application",
                    RiskLevel::Reversible,
                    Capability::Applications
                )
            ]
        );
    }

    #[test]
    fn should_number_labels_when_two_entries_look_the_same() {
        // Arrange
        let apps = vec![app("jeu", "Jeu"), app("jeu", "Jeu")];

        // Act
        let labels: Vec<String> = listed(apps).into_iter().map(|app| app.label).collect();

        // Assert
        assert_eq!(labels, ["Jeu (jeu.exe)", "Jeu (jeu.exe) n° 2"]);
    }

    #[test]
    fn should_ignore_case_accents_and_apostrophe_when_folding() {
        // Act
        let text = folded(" Outil Capture d’Écran ");

        // Assert
        assert_eq!(text, "outil capture d'ecran");
    }
}
