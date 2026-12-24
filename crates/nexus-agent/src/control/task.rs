//! Tâche menée dans une application (ADR-0023, D8 et D9) : Claude regarde la fenêtre, demande des gestes, et
//! NEXUS les fait un par un. Tout se passe dans des requêtes à part ; les images disparaissent à la fin.

use std::sync::Arc;
use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaContentBlockParam, BetaImageBlockParam, BetaMessage,
    BetaMessageParam, BetaStopReason, BetaToolResultBlockParam, BetaToolUseBlock,
};
use nexus_core::{Capability, MicroUsd};
use nexus_storage::AppList;

use super::exchange::{calls, request, written};
use super::gesture::{self, Gesture};
use super::pilot::{CallReason, PilotError, PilotedWindow, WindowPilot};
use crate::confirmation::ConfirmationText;
use crate::error::AgentError;
use crate::model::MODEL;
use crate::screen::{Screenshot, encode, fitted_within};
use crate::settings::current;
use crate::side::SideRequests;
use crate::tools::ToolContext;

/// Nom de l'outil qui lance une tâche.
pub(crate) const TOOL: &str = "use_application";

/// Dépense et actions permises par un accord.
const TRANCHE: MicroUsd = MicroUsd::from_micros(500_000);
const ACTIONS_PER_TRANCHE: usize = 30;

/// Taille des images de la fenêtre : assez pour viser juste, sans payer un écran entier à chaque étape.
const MAX_EDGE: u32 = 1_568;
const MAX_PATCHES: u32 = 1_600;
/// Au-delà, la requête approcherait de la taille que l'API refuse.
const MAX_IMAGES_BYTES: usize = 18_000_000;
/// Une partie de la fenêtre est agrandie jusque-là pour rendre lisible un petit texte.
const MAX_ZOOM: u32 = 3;

/// Temps laissé à l'application pour réagir avant une image : trop tôt, Claude croirait le geste manqué.
const SETTLING: Duration = Duration::from_millis(400);

/// Texte exact attendu par l'API pour les gestes qui suivent un échec.
const HALTED: &str = "Not executed: an earlier computer action in this turn failed.";
const DONE: &str = "OK";

const USER_ACTIVE: &str =
    "L'utilisateur a touché à la souris ou au clavier : la tâche s'est arrêtée.";
const AWAY: &str = "Windows s'est verrouillé : la tâche s'est arrêtée.";
const COVERED: &str = "Une autre fenêtre est passée devant celle de la tâche : elle s'est arrêtée.";
const CLOSED: &str = "La fenêtre de la tâche s'est fermée.";
const PASSWORD: &str = "NEXUS n'écrit jamais dans un champ de mot de passe.";
const CHANGED: &str = "La cible a changé juste avant l'action. Reprends une capture.";
const UNSUPPORTED: &str = "Point hors de la dernière capture, ou touche impossible à taper.";
const UNAVAILABLE: &str = "L'application n'a pas répondu. Reprends une capture.";
const SILENT: &str = "Windows ou l'application n'a pas répondu : la tâche s'est arrêtée.";
const NOT_ALLOWED: &str =
    "L'autorisation a été retirée dans les réglages : la tâche s'est arrêtée.";
const NOT_EXTENDED: &str =
    "La tâche a atteint sa limite de dépense ou d'actions, et l'utilisateur ne l'a pas prolongée.";
const NO_BUDGET: &str = "Le budget du mois est épuisé : la tâche s'est arrêtée.";
const NO_ANSWER: &str = "La connexion avec Claude a échoué : la tâche s'est arrêtée.";
const NOT_FINISHED: &str = "Claude n'a pas mené la tâche à son terme.";
const TOO_LONG: &str = "La tâche est trop longue pour continuer.";
const INTERNAL: &str = "Une erreur de NEXUS a arrêté la tâche.";

/// Réponse à un geste : fait, ou la raison à donner à Claude.
pub(super) type Told = Result<(), &'static str>;

/// Fin de la tâche avant que Claude ne la dise terminée.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// Arrêt d'urgence.
    Cancelled,
    /// Raison à donner à l'utilisateur.
    Ended(&'static str),
}

impl Stop {
    /// Arrêt sur une erreur de stockage ou de fil.
    pub(super) fn internal(error: AgentError) -> Self {
        tracing::warn!(%error, "tâche arrêtée par une erreur");
        Self::Ended(INTERNAL)
    }
}

impl PilotError {
    /// Ce que l'échec devient : une raison donnée à Claude, qui peut essayer autrement, ou la fin de la tâche.
    pub(super) const fn told(self) -> Result<Told, Stop> {
        Err(Stop::Ended(match self {
            Self::Password => return Ok(Err(PASSWORD)),
            Self::Changed => return Ok(Err(CHANGED)),
            Self::Unsupported => return Ok(Err(UNSUPPORTED)),
            Self::Unavailable => return Ok(Err(UNAVAILABLE)),
            Self::UserActive => USER_ACTIVE,
            Self::Away => AWAY,
            Self::Covered => COVERED,
            Self::NoWindow | Self::Elevated => CLOSED,
        }))
    }

    /// Fin de la tâche, quand rien d'autre ne peut être essayé.
    pub(super) const fn ending(self) -> Stop {
        match self.told() {
            Err(stop) => stop,
            Ok(_) => Stop::Ended(SILENT),
        }
    }
}

/// Application de la tâche.
#[derive(Clone)]
pub(crate) struct TaskApp {
    pub(crate) id: String,
    /// Nom montré à l'utilisateur.
    pub(crate) name: String,
}

/// Tâche acceptée par l'utilisateur.
pub(crate) struct Task<'a> {
    pub(super) context: &'a ToolContext,
    pilot: Arc<dyn WindowPilot>,
    window: Arc<dyn PilotedWindow>,
    pub(super) app: TaskApp,
    goal: String,
    /// Dépense et actions depuis le dernier accord.
    spent: MicroUsd,
    actions: usize,
    /// Gestes faits depuis le début.
    pub(super) steps: u32,
    images_bytes: usize,
    /// Texte écrit depuis le dernier accord, à montrer au suivant.
    pub(super) written: String,
    /// Un champ d'une ligne a été modifié, et son contenu n'est pas encore jugé.
    pub(super) has_open_line: bool,
    /// Un geste vient d'être fait : l'application y réagit peut-être encore.
    pub(super) is_settling: bool,
}

/// Ce que la tâche a donné. Le texte vient de Claude, qui a lu la fenêtre : c'est un contenu extérieur.
pub(crate) struct Report {
    pub(crate) steps: u32,
    /// Raison de l'arrêt, si la tâche n'est pas allée à son terme.
    pub(crate) stopped: Option<&'static str>,
    pub(crate) text: String,
}

impl<'a> Task<'a> {
    pub(crate) const fn new(
        context: &'a ToolContext,
        pilot: Arc<dyn WindowPilot>,
        window: Arc<dyn PilotedWindow>,
        app: TaskApp,
        goal: String,
    ) -> Self {
        Self {
            context,
            pilot,
            window,
            app,
            goal,
            spent: MicroUsd::from_micros(0),
            actions: 0,
            steps: 0,
            images_bytes: 0,
            written: String::new(),
            has_open_line: false,
            is_settling: false,
        }
    }

    /// Mène la tâche ; rien si l'arrêt d'urgence l'interrompt.
    pub(crate) async fn run(mut self) -> Option<Report> {
        let (stopped, text) = match self.work().await {
            Ok(text) => (None, text),
            Err(Stop::Cancelled) => return None,
            Err(Stop::Ended(reason)) => (Some(reason), String::new()),
        };
        tracing::info!(
            steps = self.steps,
            finished = stopped.is_none(),
            "tâche finie"
        );
        Some(Report {
            steps: self.steps,
            stopped,
            text,
        })
    }

    async fn work(&mut self) -> Result<String, Stop> {
        self.still_allowed().await?;
        self.take_over().await?;
        let goal = format!("Application : {}\nTâche : {}", self.app.name, self.goal);
        let mut messages = vec![BetaMessageParam::user(goal)];
        loop {
            self.still_allowed().await?;
            self.renew().await?;
            let reply = self.ask(messages.clone()).await?;
            match reply.stop_reason {
                Some(BetaStopReason::ToolUse) => {}
                Some(BetaStopReason::EndTurn) => {
                    return written(&reply).ok_or(Stop::Ended(NOT_FINISHED));
                }
                _ => {
                    tracing::warn!(stop_reason = ?reply.stop_reason, "tâche sans fin lisible");
                    return Err(Stop::Ended(NOT_FINISHED));
                }
            }
            let calls = calls(&reply);
            if calls.is_empty() {
                return Err(Stop::Ended(NOT_FINISHED));
            }
            messages.push(reply.into());
            messages.push(BetaMessageParam::user(self.batch(&calls).await?));
        }
    }

    async fn ask(&mut self, messages: Vec<BetaMessageParam>) -> Result<BetaMessage, Stop> {
        // Le budget a pu baisser depuis le début de la tâche.
        let side = SideRequests {
            monthly_budget: current(&self.context.settings).monthly_budget,
            ..self.context.side.clone()
        };
        let asked = side.ask_priced(request(messages), &MODEL).await;
        if self.context.side.cancel.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let (reply, cost) = asked.map_err(|error| {
            tracing::warn!(%error, "requête de la tâche en échec");
            Stop::Ended(match error {
                AgentError::BudgetExhausted => NO_BUDGET,
                _ => NO_ANSWER,
            })
        })?;
        self.spent = self.spent.saturating_add(cost);
        Ok(reply)
    }

    /// Fait les gestes dans l'ordre et s'arrête au premier échec. Le dernier geste réussi porte une image, pour
    /// que Claude voie toujours l'état de la fenêtre.
    async fn batch(
        &mut self,
        calls: &[BetaToolUseBlock],
    ) -> Result<Vec<BetaContentBlockParam>, Stop> {
        let mut results: Vec<BetaToolResultBlockParam> = Vec::new();
        let mut last_done = None;
        let mut is_seen = false;
        let mut has_failed = false;
        for call in calls {
            if has_failed {
                results.push(call.error_result(HALTED));
                continue;
            }
            match self.gesture(call).await? {
                Ok(image) => {
                    last_done = Some(results.len());
                    is_seen = matches!(image, Some(Seen::Window(_)));
                    results.push(match image {
                        Some(Seen::Window(image) | Seen::Part(image)) => {
                            call.result(DONE).add_block(image)
                        }
                        None => call.result(DONE),
                    });
                }
                Err(message) => {
                    has_failed = true;
                    results.push(call.error_result(message));
                }
            }
        }
        if let Some(last) = last_done.filter(|_| !is_seen)
            && let (Some(call), Some(result)) = (calls.get(last), results.get_mut(last))
        {
            *result = match self.look().await? {
                Ok(image) => result.clone().add_block(image),
                Err(message) => call.result(format!("{DONE}, mais sans image. {message}")),
            };
        }
        Ok(results.into_iter().map(Into::into).collect())
    }

    async fn gesture(
        &mut self,
        call: &BetaToolUseBlock,
    ) -> Result<Result<Option<Seen>, &'static str>, Stop> {
        if self.context.side.cancel.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let gesture = match gesture::read(call) {
            Ok(gesture) => gesture,
            Err(message) => return Ok(Err(message)),
        };
        match gesture {
            Gesture::Look => Ok(self.look().await?.map(|image| Some(Seen::Window(image)))),
            Gesture::Zoom(area) => {
                self.settle().await?;
                let part = self
                    .on_window(move |window| window.enlarged(area, enlarged_size))
                    .await?;
                match part {
                    Ok(part) => Ok(Ok(Some(Seen::Part(self.image(part).await?)))),
                    Err(message) => Ok(Err(message)),
                }
            }
            Gesture::Wait(wait) => {
                self.pause(wait).await?;
                Ok(Ok(None))
            }
            Gesture::Act { act, repeat } => {
                for _ in 0..repeat {
                    if self.context.side.cancel.is_cancelled() {
                        return Err(Stop::Cancelled);
                    }
                    self.renew().await?;
                    self.actions += 1;
                    if let Err(message) = self.step(&act).await? {
                        return Ok(Err(message));
                    }
                }
                Ok(Ok(None))
            }
        }
    }

    /// Attend `wait`, sauf arrêt d'urgence.
    async fn pause(&self, wait: Duration) -> Result<(), Stop> {
        tokio::select! {
            biased;
            () = self.context.side.cancel.cancelled() => Err(Stop::Cancelled),
            () = tokio::time::sleep(wait) => Ok(()),
        }
    }

    pub(super) async fn settle(&mut self) -> Result<(), Stop> {
        if std::mem::take(&mut self.is_settling) {
            self.pause(SETTLING).await?;
        }
        Ok(())
    }

    async fn look(&mut self) -> Result<Result<BetaImageBlockParam, &'static str>, Stop> {
        self.settle().await?;
        match self.on_window(|window| window.picture(window_size)).await? {
            Ok(image) => Ok(Ok(self.image(image).await?)),
            Err(message) => Ok(Err(message)),
        }
    }

    async fn image(&mut self, image: Screenshot) -> Result<BetaImageBlockParam, Stop> {
        let encoded = tokio::task::spawn_blocking(move || encode(&image))
            .await
            .map_err(|error| lost(&error))?
            .map_err(|_| Stop::Ended(INTERNAL))?;
        self.images_bytes += encoded.0.len();
        if self.images_bytes > MAX_IMAGES_BYTES {
            return Err(Stop::Ended(TOO_LONG));
        }
        Ok(BetaImageBlockParam::from_bytes(
            &encoded.0,
            BetaBase64ImageSourceMediaType::Png,
        ))
    }

    /// Demande une nouvelle tranche quand celle de l'accord est épuisée.
    async fn renew(&mut self) -> Result<(), Stop> {
        if self.spent < TRANCHE && self.actions < ACTIONS_PER_TRANCHE {
            return Ok(());
        }
        let text = ConfirmationText {
            action: "tools.control.extend",
            detail: self.goal.clone(),
            place: Some(self.app.name.clone()),
            replaced: None,
        };
        if !self.ask_user(text, CallReason::Limit).await? {
            return Err(Stop::Ended(NOT_EXTENDED));
        }
        self.spent = MicroUsd::from_micros(0);
        self.actions = 0;
        self.still_allowed().await?;
        self.take_over().await
    }

    /// Relit les réglages : une capacité, une application ou le budget retirés arrêtent la tâche.
    pub(super) async fn still_allowed(&self) -> Result<(), Stop> {
        let settings = current(&self.context.settings);
        let capabilities = settings.capabilities;
        if !capabilities.contains(Capability::Input) || !capabilities.contains(Capability::Screen) {
            return Err(Stop::Ended(NOT_ALLOWED));
        }
        let id = self.app.id.clone();
        let (controlled, blocked) = self
            .context
            .store
            .run(move |store| {
                let has = |list| {
                    let apps = store.chosen_apps(list)?;
                    Ok::<_, nexus_storage::StorageError>(apps.iter().any(|app| app.id == id))
                };
                Ok::<_, nexus_storage::StorageError>((
                    has(AppList::Controlled)?,
                    has(AppList::Blocked)?,
                ))
            })
            .await
            .map_err(Stop::internal)?;
        if controlled && !blocked {
            Ok(())
        } else {
            Err(Stop::Ended(NOT_ALLOWED))
        }
    }

    pub(super) async fn take_over(&self) -> Result<(), Stop> {
        let cancel = self.context.side.cancel.clone();
        let taken = self
            .in_window(move |window| window.take_over(&cancel))
            .await?;
        if self.context.side.cancel.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        // Rien à essayer autrement : sans la main, la tâche s'arrête.
        taken.map_err(PilotError::ending)
    }

    /// Appelle la fenêtre ; un échec devient une raison pour Claude, ou la fin de la tâche.
    pub(super) async fn on_window<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn PilotedWindow) -> Result<T, PilotError> + Send + 'static,
    ) -> Result<Result<T, &'static str>, Stop> {
        match self.in_window(call).await? {
            Ok(value) => Ok(Ok(value)),
            Err(error) => match error.told()? {
                Err(message) => Ok(Err(message)),
                Ok(()) => Err(Stop::Ended(INTERNAL)),
            },
        }
    }

    /// Appelle la fenêtre hors du fil asynchrone.
    pub(super) async fn in_window<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn PilotedWindow) -> Result<T, PilotError> + Send + 'static,
    ) -> Result<Result<T, PilotError>, Stop> {
        let window = Arc::clone(&self.window);
        let called = tokio::task::spawn_blocking(move || call(window.as_ref())).await;
        called.map_err(|error| lost(&error))
    }

    pub(super) async fn on_pilot(
        &self,
        call: impl FnOnce(&dyn WindowPilot) + Send + 'static,
    ) -> Result<(), Stop> {
        let pilot = Arc::clone(&self.pilot);
        let called = tokio::task::spawn_blocking(move || call(pilot.as_ref())).await;
        called.map_err(|error| lost(&error))
    }
}

/// Appel à Windows interrompu par une panique.
fn lost(error: &tokio::task::JoinError) -> Stop {
    tracing::error!(%error, "appel à la fenêtre de la tâche interrompu");
    Stop::Ended(INTERNAL)
}

/// Image rendue par un geste.
enum Seen {
    Window(BetaImageBlockParam),
    Part(BetaImageBlockParam),
}

fn window_size(width: u32, height: u32) -> (u32, u32) {
    fitted_within(width, height, MAX_EDGE, MAX_PATCHES)
}

fn enlarged_size(width: u32, height: u32) -> (u32, u32) {
    let larger = |scale: u32| (width.saturating_mul(scale), height.saturating_mul(scale));
    (1..=MAX_ZOOM)
        .rev()
        .map(larger)
        .find(|&(width, height)| window_size(width, height) == (width, height))
        .unwrap_or_else(|| window_size(width, height))
}
