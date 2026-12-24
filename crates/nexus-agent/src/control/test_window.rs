//! Fausse fenêtre pour les tests d'une tâche : elle note les gestes au lieu de les faire.

use std::sync::{Arc, Mutex};

use tokio_util::sync::CancellationToken;

use super::{
    CallReason, KeyPress, PictureArea, PilotError, PilotedWindow, Target, TargetKind, WindowAct,
    WindowPilot,
};
use crate::applications::{LaunchError, OpenableApp};
use crate::screen::Screenshot;

/// Fenêtre dont chaque élément est `target`, sauf erreur prévue.
pub(crate) struct FakeWindow {
    pub(crate) target: Target,
    /// Erreur rendue par chaque geste.
    pub(crate) failure: Option<PilotError>,
    /// Erreur rendue à la prise en main.
    pub(crate) refusal: Option<PilotError>,
    /// Erreur rendue par la vérification qui précède une demande.
    pub(crate) moved: Option<PilotError>,
    /// Erreur rendue à chaque image.
    pub(crate) blind: Option<PilotError>,
    /// Pages affichées à chaque lecture ; la dernière reste. Aucune hors d'un navigateur.
    pub(crate) pages: Mutex<Vec<Vec<String>>>,
    /// Annulé au premier geste.
    pub(crate) stop: Option<CancellationToken>,
    log: Mutex<Vec<String>>,
}

impl FakeWindow {
    pub(crate) fn showing(kind: TargetKind, name: &str) -> Self {
        Self {
            target: Target {
                names: vec![name.to_owned()],
                kind,
                is_password: false,
                is_adjustable: false,
                value: None,
                in_browser: false,
                part: None,
            },
            failure: None,
            refusal: None,
            moved: None,
            blind: None,
            pages: Mutex::new(Vec::new()),
            stop: None,
            log: Mutex::new(Vec::new()),
        }
    }

    /// Ce que la fenêtre a vu passer, dans l'ordre.
    pub(crate) fn log(&self) -> Vec<String> {
        self.log.lock().expect("verrou libre").clone()
    }

    fn note(&self, event: impl Into<String>) {
        self.log.lock().expect("verrou libre").push(event.into());
    }
}

const fn image() -> Screenshot {
    Screenshot {
        width: 1,
        height: 1,
        rgb: Vec::new(),
    }
}

impl PilotedWindow for FakeWindow {
    fn take_over(&self, _cancel: &CancellationToken) -> Result<(), PilotError> {
        self.note("main prise");
        self.refusal.map_or(Ok(()), Err)
    }

    fn check(&self) -> Result<(), PilotError> {
        self.moved.map_or(Ok(()), Err)
    }

    fn pages(&self) -> Result<Option<Vec<String>>, PilotError> {
        let mut pages = self.pages.lock().expect("verrou libre");
        if pages.len() > 1 {
            return Ok(Some(pages.remove(0)));
        }
        Ok(pages.first().cloned())
    }

    fn picture(&self, _fit: fn(u32, u32) -> (u32, u32)) -> Result<Screenshot, PilotError> {
        self.note("image");
        if let Some(error) = self.blind {
            return Err(error);
        }
        Ok(Screenshot {
            rgb: vec![255, 0, 0],
            ..image()
        })
    }

    fn enlarged(
        &self,
        _area: PictureArea,
        _fit: fn(u32, u32) -> (u32, u32),
    ) -> Result<Screenshot, PilotError> {
        self.note("détail");
        Ok(Screenshot {
            rgb: vec![0, 0, 255],
            ..image()
        })
    }

    fn target(&self, _act: &WindowAct) -> Result<Target, PilotError> {
        Ok(self.target.clone())
    }

    fn focused(&self) -> Result<Target, PilotError> {
        Ok(self.target.clone())
    }

    fn perform(&self, act: &WindowAct) -> Result<(), PilotError> {
        if let Some(stop) = &self.stop {
            stop.cancel();
        }
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        self.note(match act {
            WindowAct::Click { at, times, .. } => format!("clic {} {} ×{times}", at.x, at.y),
            WindowAct::Scroll { down, .. } => format!("molette {down}"),
            WindowAct::Press(KeyPress { key, .. }) => format!("touche {key:?}"),
            WindowAct::Write(text) => format!("texte {text}"),
        });
        Ok(())
    }
}

/// Bureau où seule l'application `notes` existe, ouverte dans `window`.
pub(crate) struct FakePilot {
    window: Result<Arc<FakeWindow>, PilotError>,
    calls: Mutex<Vec<CallReason>>,
}

impl FakePilot {
    pub(crate) fn with(window: Result<Arc<FakeWindow>, PilotError>) -> Arc<Self> {
        Arc::new(Self {
            window,
            calls: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn calls(&self) -> Vec<CallReason> {
        self.calls.lock().expect("verrou libre").clone()
    }
}

impl WindowPilot for FakePilot {
    fn controllable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        Ok(vec![OpenableApp {
            id: "notes".to_owned(),
            name: "Bloc-notes".to_owned(),
            opens: "Store".to_owned(),
        }])
    }

    fn find(&self, _app: &OpenableApp) -> Result<Arc<dyn PilotedWindow>, PilotError> {
        let window: Arc<FakeWindow> = self.window.clone()?;
        Ok(window)
    }

    fn call_user(&self, reason: CallReason) {
        self.calls.lock().expect("verrou libre").push(reason);
    }

    fn end_call(&self) {}
}
