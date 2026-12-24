//! Fenêtres où l'agent peut agir (ADR-0023) : seulement celles d'une application que le filtre propose. Le
//! choix du profil est vérifié par l'agent, à chaque tâche et à chaque étape.

use std::sync::Arc;

use nexus_agent::{CallReason, LaunchError, OpenableApp, PilotError, PilotedWindow, WindowPilot};
use nexus_storage::AppList;

use crate::apps::{AppCatalog, AppCatalogError, AppSource, offered_apps, openable};

/// Fenêtres ouvertes sur le PC.
pub trait WindowDesk: Send + Sync {
    /// Fenêtre ouverte du programme de `source`, sans y toucher. L'appel bloque.
    ///
    /// # Errors
    ///
    /// [`PilotError`] si aucune fenêtre de ce programme ne peut être pilotée.
    fn find(&self, source: &AppSource) -> Result<Arc<dyn PilotedWindow>, PilotError>;

    /// Appelle l'utilisateur, sans rien dire de la tâche. Un échec est journalisé.
    fn call_user(&self, reason: CallReason);

    /// Retire l'appel.
    fn end_call(&self);
}

/// Accès aux fenêtres donné à l'agent.
#[must_use]
pub fn window_pilot(
    catalog: Arc<dyn AppCatalog>,
    desk: Arc<dyn WindowDesk>,
) -> Arc<dyn WindowPilot> {
    Arc::new(FilteredPilot { catalog, desk })
}

struct FilteredPilot {
    catalog: Arc<dyn AppCatalog>,
    desk: Arc<dyn WindowDesk>,
}

impl WindowPilot for FilteredPilot {
    fn controllable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        let offered = offered_apps(self.catalog.as_ref(), AppList::Controlled)
            .map_err(|AppCatalogError| LaunchError::Unavailable)?;
        Ok(offered.values().map(openable).collect())
    }

    fn find(&self, app: &OpenableApp) -> Result<Arc<dyn PilotedWindow>, PilotError> {
        let mut offered = offered_apps(self.catalog.as_ref(), AppList::Controlled)
            .map_err(|AppCatalogError| PilotError::Unavailable)?;
        // Relue : l'application a pu changer depuis que l'agent l'a choisie.
        let installed = offered.remove(&app.id).ok_or(PilotError::NoWindow)?;
        if openable(&installed) != *app {
            return Err(PilotError::NoWindow);
        }
        self.desk.find(&installed.source)
    }

    fn call_user(&self, reason: CallReason) {
        self.desk.call_user(reason);
    }

    fn end_call(&self) {
        self.desk.end_call();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use nexus_agent::CancellationToken;

    use super::*;
    use crate::apps::InstalledApp;

    struct Pc(Vec<InstalledApp>);

    impl AppCatalog for Pc {
        fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
            Ok(self.0.clone())
        }

        fn open(
            &self,
            _app: &InstalledApp,
            _cancel: &CancellationToken,
        ) -> Result<(), LaunchError> {
            Err(LaunchError::Unavailable)
        }
    }

    /// Bureau sans fenêtre, qui retient les programmes cherchés.
    #[derive(Default)]
    struct EmptyDesk(Mutex<Vec<String>>);

    impl WindowDesk for EmptyDesk {
        fn find(&self, source: &AppSource) -> Result<Arc<dyn PilotedWindow>, PilotError> {
            let AppSource::Shortcut { target, .. } = source else {
                return Err(PilotError::Unavailable);
            };
            self.0.lock().expect("verrou libre").push(target.clone());
            Err(PilotError::Elevated)
        }

        fn call_user(&self, _reason: CallReason) {}

        fn end_call(&self) {}
    }

    fn shortcut(name: &str, target: &str) -> InstalledApp {
        InstalledApp {
            id: name.to_lowercase(),
            name: name.to_owned(),
            source: AppSource::Shortcut {
                target: target.to_owned(),
                has_arguments: false,
            },
        }
    }

    fn pilot() -> (Arc<dyn WindowPilot>, Arc<EmptyDesk>) {
        let desk = Arc::new(EmptyDesk::default());
        let pc = Pc(vec![
            shortcut("Paint", r"C:\Apps\paint.exe"),
            shortcut("Terminal", r"C:\Apps\pwsh.exe"),
        ]);
        let shared: Arc<dyn WindowDesk> = Arc::<EmptyDesk>::clone(&desk);
        (window_pilot(Arc::new(pc), shared), desk)
    }

    fn asked(id: &str, name: &str, opens: &str) -> OpenableApp {
        OpenableApp {
            id: id.to_owned(),
            name: name.to_owned(),
            opens: opens.to_owned(),
        }
    }

    #[test]
    fn should_list_only_controllable_apps_when_agent_asks() {
        // Act
        let apps = pilot().0.controllable().expect("liste lue");

        // Assert
        let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Paint"]);
    }

    #[test]
    fn should_look_for_its_program_when_app_is_controllable() {
        // Arrange
        let (pilot, desk) = pilot();

        // Act
        let found = pilot.find(&asked("paint", "Paint", "paint.exe"));

        // Assert
        assert_eq!(found.err(), Some(PilotError::Elevated));
        assert_eq!(
            *desk.0.lock().expect("verrou libre"),
            [r"C:\Apps\paint.exe"]
        );
    }

    #[test]
    fn should_look_for_nothing_when_app_is_refused_or_changed() {
        // Arrange
        let (pilot, desk) = pilot();

        // Act
        let found = [
            asked("terminal", "Terminal", "pwsh.exe"),
            asked("paint", "Paint", "autre.exe"),
        ]
        .map(|app| pilot.find(&app).err());

        // Assert
        assert_eq!(found, [Some(PilotError::NoWindow); 2]);
        assert!(desk.0.lock().expect("verrou libre").is_empty());
    }
}
