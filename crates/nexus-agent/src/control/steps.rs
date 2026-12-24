//! Une action de la tâche : règles, accord de plus s'il le faut, journal, puis geste (ADR-0023, D6 et D10).

use nexus_core::{Capability, Decision, RiskLevel};
use nexus_storage::{ActionOutcome, AuditEntry, UserResponse};

use super::pilot::{CallReason, PilotError, WindowAct};
use super::rules::{ControlKey, KeyPress, Permission, Target, for_click, for_key, for_text};
use super::task::{Stop, Task, Told};
use crate::confirmation::{ConfirmationAnswer, ConfirmationRequest, ConfirmationText};
use crate::events::{TurnEvent, emit};

/// Longueur maximale du nom d'un élément montré à l'utilisateur.
const MAX_NAME_CHARS: usize = 300;

const NEVER: &str = "NEXUS ne fait jamais cela : mot de passe, programme à lancer, copier-coller ou \
     raccourci inconnu. Fais autrement, ou termine la tâche en l'expliquant.";
const REJECTED: &str = "L'utilisateur a refusé une action de la tâche, ou n'a pas répondu.";
const UNNAMED: &str = "(élément que l'application ne nomme pas)";

impl WindowAct {
    /// Nom de l'action dans le journal.
    const fn audited_name(&self) -> &'static str {
        match self {
            Self::Click { .. } => "use_application.click",
            Self::Scroll { .. } => "use_application.scroll",
            Self::Press(_) => "use_application.press",
            Self::Write(_) => "use_application.write",
        }
    }

    /// Clé i18n de la question posée à l'utilisateur.
    const fn question(&self) -> &'static str {
        match self {
            Self::Click { .. } | Self::Scroll { .. } => "tools.control.click",
            Self::Press(_) => "tools.control.press",
            Self::Write(_) => "tools.control.write",
        }
    }

    /// Nom de l'action pour le bandeau de l'interface.
    const fn step_name(&self) -> &'static str {
        match self {
            Self::Click { .. } => "click",
            Self::Scroll { .. } => "scroll",
            Self::Press(_) => "press",
            Self::Write(_) => "write",
        }
    }
}

/// Accord que demande `act` sur `target`.
fn permission(act: &WindowAct, target: Option<&Target>) -> Permission {
    match (act, target) {
        (WindowAct::Scroll { .. }, _) => Permission::Granted,
        (WindowAct::Click { times, .. }, Some(target)) => for_click(target, *times),
        (WindowAct::Press(press), Some(target)) => for_key(target, *press),
        (WindowAct::Write(text), Some(target)) => for_text(target, text),
        (_, None) => Permission::Refused,
    }
}

/// Nom de l'élément visé, puis celui du bouton qui le contient.
fn described(target: Option<&Target>) -> String {
    let mut names: Vec<&str> = target
        .map(|target| target.names.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .collect();
    names.dedup();
    if names.is_empty() {
        return UNNAMED.to_owned();
    }
    let text = names.join(" — ");
    if text.chars().count() <= MAX_NAME_CHARS {
        return text;
    }
    let mut cut: String = text.chars().take(MAX_NAME_CHARS).collect();
    cut.push('…');
    cut
}

fn key_name(press: KeyPress) -> String {
    let key = match press.key {
        ControlKey::Character(letter) => letter.to_uppercase().to_string(),
        ControlKey::Enter => "Entrée".to_owned(),
        ControlKey::Tab => "Tab".to_owned(),
        ControlKey::Escape => "Échap".to_owned(),
        ControlKey::Space => "Espace".to_owned(),
        ControlKey::Backspace => "Retour arrière".to_owned(),
        ControlKey::Delete => "Suppr".to_owned(),
        ControlKey::Home => "Début".to_owned(),
        ControlKey::End => "Fin".to_owned(),
        ControlKey::PageUp => "Page précédente".to_owned(),
        ControlKey::PageDown => "Page suivante".to_owned(),
        ControlKey::Left => "Flèche gauche".to_owned(),
        ControlKey::Right => "Flèche droite".to_owned(),
        ControlKey::Up => "Flèche haut".to_owned(),
        ControlKey::Down => "Flèche bas".to_owned(),
    };
    let ctrl = if press.ctrl { "Ctrl + " } else { "" };
    let shift = if press.shift { "Maj + " } else { "" };
    format!("{ctrl}{shift}{key}")
}

impl Task<'_> {
    /// Fait `act` si les règles et l'utilisateur le permettent.
    pub(super) async fn step(&mut self, act: &WindowAct) -> Result<Told, Stop> {
        let read = act.clone();
        let target = match self.on_window(move |window| window.target(&read)).await? {
            Ok(target) => target,
            Err(message) => return Ok(Err(message)),
        };
        let response = match permission(act, target.as_ref()) {
            Permission::Granted => None,
            Permission::Ask => {
                self.agree(act, target.as_ref()).await?;
                Some(UserResponse::Approved)
            }
            Permission::Refused => {
                self.record(act, Decision::Deny, None, ActionOutcome::NotRun)
                    .await?;
                return Ok(Err(NEVER));
            }
        };
        let decision = response.map_or(Decision::Allow, |_| Decision::Confirm);
        // Sans trace de l'intention, rien ne se fait.
        self.record(act, decision, response, ActionOutcome::Started)
            .await?;
        self.steps += 1;
        emit(
            &self.context.events,
            TurnEvent::Acting {
                application: self.app.name.clone(),
                gesture: act.step_name(),
            },
        );
        let done = act.clone();
        let acted = self.in_window(move |window| window.perform(&done)).await?;
        let outcome = match acted {
            Ok(()) => ActionOutcome::Succeeded,
            Err(_) => ActionOutcome::Failed,
        };
        self.record(act, decision, response, outcome).await?;
        acted.map_or_else(PilotError::told, |()| Ok(Ok(())))
    }

    /// Demande un accord pour `act`, puis reprend la main dans la fenêtre. Un refus termine la tâche.
    async fn agree(&self, act: &WindowAct, target: Option<&Target>) -> Result<(), Stop> {
        let element = described(target);
        let (detail, place) = match act {
            WindowAct::Click { .. } | WindowAct::Scroll { .. } => (element, self.app.name.clone()),
            WindowAct::Press(press) => (key_name(*press), format!("{} : {element}", self.app.name)),
            WindowAct::Write(text) => (text.clone(), format!("{} : {element}", self.app.name)),
        };
        let text = ConfirmationText {
            action: act.question(),
            detail,
            place: Some(place),
            replaced: None,
        };
        if self.ask_user(text, CallReason::Sensitive).await? {
            self.still_allowed().await?;
            return self.take_over().await;
        }
        let rejected = Some(UserResponse::Rejected);
        self.record(act, Decision::Confirm, rejected, ActionOutcome::NotRun)
            .await?;
        Err(Stop::Ended(REJECTED))
    }

    /// Appelle l'utilisateur et attend sa réponse ; l'arrêt d'urgence interrompt l'attente.
    pub(super) async fn ask_user(
        &self,
        text: ConfirmationText,
        reason: CallReason,
    ) -> Result<bool, Stop> {
        let request = ConfirmationRequest {
            tool: super::task::TOOL,
            capability: Capability::Input,
            risk: RiskLevel::Sensitive,
            text,
        };
        self.on_pilot(move |pilot| pilot.call_user(reason)).await?;
        let answer = tokio::select! {
            biased;
            () = self.context.side.cancel.cancelled() => None,
            answer = self.context.confirmer.confirm(&request) => Some(answer),
        };
        self.on_pilot(|pilot| pilot.end_call()).await?;
        match answer {
            Some(answer) => Ok(answer == ConfirmationAnswer::Approved),
            None => Err(Stop::Cancelled),
        }
    }

    /// Consigne le type de l'action, jamais ce qu'elle vise ni ce qu'elle écrit.
    async fn record(
        &self,
        act: &WindowAct,
        decision: Decision,
        user_response: Option<UserResponse>,
        outcome: ActionOutcome,
    ) -> Result<(), Stop> {
        let entry = AuditEntry {
            tool: act.audited_name(),
            capability: Capability::Input,
            risk: RiskLevel::Sensitive,
            decision,
            user_response,
            outcome,
            call_id: None,
        };
        let now = self.context.side.clock.now();
        let recorded = self
            .context
            .store
            .run(move |store| store.record_action(&entry, now));
        recorded.await.map_err(Stop::internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::TargetKind;

    fn target(names: &[&str]) -> Target {
        Target {
            names: names.iter().map(|&name| name.to_owned()).collect(),
            kind: TargetKind::Control,
            is_password: false,
            in_browser: false,
        }
    }

    #[test]
    fn should_name_button_when_icon_repeats_or_lacks_a_name() {
        // Act
        let texts = [
            described(Some(&target(&["", "Envoyer"]))),
            described(Some(&target(&["Envoyer", "Envoyer"]))),
            described(Some(&target(&[" "]))),
        ];

        // Assert
        assert_eq!(texts, ["Envoyer", "Envoyer", UNNAMED]);
    }

    #[test]
    fn should_cut_name_when_application_gives_a_whole_page() {
        // Act
        let text = described(Some(&target(&[&"a".repeat(5_000)])));

        // Assert
        assert_eq!(text.chars().count(), MAX_NAME_CHARS + 1);
    }

    #[test]
    fn should_spell_shortcut_when_shown_to_user() {
        // Act
        let name = key_name(KeyPress {
            key: ControlKey::Character('s'),
            ctrl: true,
            shift: false,
        });

        // Assert
        assert_eq!(name, "Ctrl + S");
    }

    #[test]
    fn should_refuse_when_element_is_missing() {
        // Act
        let judged = permission(&WindowAct::Write("a".to_owned()), None);

        // Assert
        assert_eq!(judged, Permission::Refused);
    }
}
