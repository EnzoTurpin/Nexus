//! Une action de la tâche : règles, accord de plus s'il le faut, journal, puis geste (ADR-0023, D6 et D10).

use std::collections::BTreeSet;

use nexus_core::{Capability, Decision, RiskLevel};
use nexus_storage::{ActionOutcome, AuditEntry, UserResponse};

use super::browser::{Sites, for_address, for_browser, leads_to_address};
use super::pilot::{CallReason, PilotError, WindowAct};
use super::rules::{
    BrowserPart, ControlKey, KeyPress, Permission, Target, TargetKind, edits, for_click, for_key,
    for_line, for_scroll, for_text, keeps_editing,
};
use super::sites::site_name;
use super::task::{CHANGED, Stop, Task, Told};
use super::visit::added_sites;
use crate::confirmation::{ConfirmationAnswer, ConfirmationRequest, ConfirmationText};
use crate::events::{TurnEvent, emit};

/// Longueur maximale d'un nom d'élément montré à l'utilisateur.
const MAX_NAME_CHARS: usize = 200;
/// Texte que NEXUS écrit au plus sans que l'utilisateur ne l'ait revu : il doit tenir dans la boîte.
const MAX_UNSEEN_CHARS: usize = 6_000;

const NEVER: &str = "NEXUS ne fait jamais cela : mot de passe, paiement, programme à lancer, copier-coller, \
     raccourci inconnu, onglet, menu ou téléchargement du navigateur. Dans une page web, les flèches et les \
     touches de page ne font pas défiler : utilise la molette. Fais autrement, ou termine la tâche en l'expliquant.";
const REJECTED: &str = "L'utilisateur a refusé une action de la tâche, ou n'a pas répondu.";
const BAD_LINE: &str = "Le champ contient le nom d'un programme, ou une adresse qui n'est pas celle d'un site : NEXUS ne le \
     valide pas. Efface-le ou \
     remplace-le, sans quitter le champ.";
const PARTLY_WRITTEN: &str = "L'écriture s'est arrêtée en route, et le début du texte est peut-être déjà là. \
     Vérifie avec une capture avant de réécrire.";
const BAD_ADDRESS: &str = "Dans la barre d'adresse, NEXUS n'écrit que l'adresse d'un site d'Internet permis, \
     ou une recherche en quelques mots, puis Entrée.";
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
            Self::Click { .. } => "tools.control.click",
            Self::Scroll { .. } => "tools.control.scroll",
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
pub(super) fn permission(act: &WindowAct, target: &Target) -> Permission {
    match act {
        WindowAct::Scroll { .. } => for_scroll(target),
        WindowAct::Click { times, .. } => for_click(target, *times),
        WindowAct::Press(press) => for_key(target, *press),
        WindowAct::Write(text) => for_text(target, text),
    }
}

/// Vrai si `act` change le contenu d'un champ d'une ligne.
fn edits_line(act: &WindowAct, target: &Target) -> bool {
    let is_edit = match act {
        WindowAct::Write(_) => true,
        WindowAct::Press(press) => edits(*press),
        WindowAct::Click { .. } | WindowAct::Scroll { .. } => false,
    };
    is_edit && target.kind == (TargetKind::Text { multiline: false })
}

/// Vrai si `act` mène à l'adresse écrite dans la barre.
fn opens_address(act: &WindowAct, target: &Target) -> bool {
    let is_enter = matches!(act, WindowAct::Press(press) if press.key == ControlKey::Enter);
    is_enter && leads_to_address(target)
}

/// Vrai si `act` laisse un champ en cours de rédaction.
fn keeps_line(act: &WindowAct) -> bool {
    match act {
        WindowAct::Write(_) => true,
        WindowAct::Press(press) => keeps_editing(*press),
        WindowAct::Click { .. } | WindowAct::Scroll { .. } => false,
    }
}

/// Nom du bouton visé, puis celui de ce qu'il contient, sur une ligne : ils viennent de l'application, et ne
/// doivent ni se cacher l'un l'autre, ni imiter le reste de la boîte.
fn described(target: &Target) -> String {
    let mut names: Vec<String> = target
        .names
        .iter()
        .rev()
        .map(|name| shortened(&name.split_whitespace().collect::<Vec<_>>().join(" ")))
        .filter(|name| !name.is_empty())
        .collect();
    names.dedup();
    let mut text = if names.is_empty() {
        UNNAMED.to_owned()
    } else {
        names.join(" — ")
    };
    // Le nom d'un lien peut mentir : son adresse est revérifiée au moment du clic.
    let address = target
        .value
        .as_deref()
        .filter(|_| target.kind == TargetKind::Link);
    if let Some(site) = address.and_then(site_name) {
        text.push_str(" → ");
        text.push_str(&site);
    }
    text
}

/// Application, et site de l'élément dans un navigateur : celui d'un cadre n'est pas toujours celui de la page.
fn place_of(app: &str, target: &Target) -> String {
    let Some(BrowserPart::Page(pages)) = &target.part else {
        return app.to_owned();
    };
    match pages.iter().find_map(|page| site_name(page)) {
        Some(site) => format!("{app} ({site})"),
        None => app.to_owned(),
    }
}

fn shortened(name: &str) -> String {
    if name.chars().count() <= MAX_NAME_CHARS {
        return name.to_owned();
    }
    let start: String = name.chars().take(MAX_NAME_CHARS).collect();
    format!("{start}… (nom coupé)")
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
        if self.visit().await? {
            return Ok(Err(CHANGED));
        }
        let read = act.clone();
        let target = match self.on_window(move |window| window.target(&read)).await? {
            Ok(target) => target,
            Err(message) => return Ok(Err(message)),
        };
        // La page a pu changer depuis que son adresse a été lue.
        if !self.knows(target.part.as_ref()) {
            return Ok(Err(CHANGED));
        }
        let line = match self.open_line(act, &target).await? {
            Ok(line) => line,
            Err(message) => return Ok(Err(message)),
        };
        if line == Permission::Refused {
            return self.never(act, BAD_LINE).await;
        }
        let judged = match self.permission(act, &target).await? {
            Permission::Granted => line,
            judged => judged,
        };
        let response = match judged {
            Permission::Granted => None,
            Permission::Ask => {
                self.agree(act, &target).await?;
                // La page a pu changer pendant la question.
                if self.visit().await? {
                    return Ok(Err(CHANGED));
                }
                Some(UserResponse::Approved)
            }
            Permission::Refused => {
                let reason = if leads_to_address(&target) {
                    BAD_ADDRESS
                } else {
                    NEVER
                };
                return self.never(act, reason).await;
            }
        };
        self.has_open_line = edits_line(act, &target) || (self.has_open_line && keeps_line(act));
        self.act(act, response).await
    }

    /// Juge le contenu d'un champ d'une ligne au moment de le quitter ou de le valider : écrit en plusieurs
    /// fois, puis corrigé, il peut dire autre chose que chacun de ses morceaux.
    async fn open_line(
        &mut self,
        act: &WindowAct,
        target: &Target,
    ) -> Result<Result<Permission, &'static str>, Stop> {
        // La destination d'une adresse se relit et se montre toujours.
        let is_opened = self.has_open_line || opens_address(act, target);
        if !is_opened || keeps_line(act) {
            return Ok(Ok(Permission::Granted));
        }
        // Lu trop tôt, le champ montrerait encore son contenu d'avant la dernière touche.
        self.settle().await?;
        let field = match self.on_window(|window| window.focused()).await? {
            Ok(field) => field,
            Err(message) => return Ok(Err(message)),
        };
        let (TargetKind::Text { multiline: false }, Some(value)) = (field.kind, &field.value)
        else {
            // Trop longue pour être lue, une adresse ne se juge pas et ne se montre pas.
            return Ok(Ok(if leads_to_address(&field) {
                Permission::Refused
            } else {
                Permission::Ask
            }));
        };
        // La fin d'une ligne ne suffit pas : « ipedia.org » n'est pas « wikipedia.org ».
        if self.written.trim_end().lines().last() != Some(value.trim_end()) {
            if !self.written.is_empty() && !self.written.ends_with('\n') {
                self.written.push('\n');
            }
            self.written.push_str(value);
            self.written.push('\n');
        }
        Ok(Ok(if leads_to_address(&field) {
            for_address(value, &added_sites(self.context).await?)
        } else {
            for_line(value)
        }))
    }

    /// Consigne un geste que NEXUS ne fait jamais, et dit pourquoi à Claude.
    async fn never(&self, act: &WindowAct, reason: &'static str) -> Result<Told, Stop> {
        let tool = act.audited_name();
        self.record(tool, Decision::Deny, None, ActionOutcome::NotRun)
            .await?;
        Ok(Err(reason))
    }

    /// Accord que demandent les règles, ou le texte déjà écrit s'il devient trop long pour être montré.
    async fn permission(&self, act: &WindowAct, target: &Target) -> Result<Permission, Stop> {
        let mut special = None;
        if target.part.is_some() {
            let none = BTreeSet::new();
            let sites = Sites {
                known: self.app.sites.as_ref().unwrap_or(&none),
                added: &added_sites(self.context).await?,
            };
            special = for_browser(act, target, &sites);
        }
        let judged = special.unwrap_or_else(|| permission(act, target));
        let WindowAct::Write(text) = act else {
            return Ok(judged);
        };
        let unseen = self.written.chars().count() + text.chars().count();
        if judged == Permission::Granted && unseen > MAX_UNSEEN_CHARS {
            return Ok(Permission::Ask);
        }
        Ok(judged)
    }

    async fn act(&mut self, act: &WindowAct, response: Option<UserResponse>) -> Result<Told, Stop> {
        let decision = response.map_or(Decision::Allow, |_| Decision::Confirm);
        // Sans trace de l'intention, rien ne se fait.
        self.record(
            act.audited_name(),
            decision,
            response,
            ActionOutcome::Started,
        )
        .await?;
        self.steps += 1;
        self.is_settling = true;
        if let WindowAct::Write(text) = act {
            self.written.push_str(text);
            self.written.push('\n');
        }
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
        self.record(act.audited_name(), decision, response, outcome)
            .await?;
        match (acted, act) {
            (Ok(()), _) => Ok(Ok(())),
            (Err(PilotError::Changed | PilotError::Unavailable), WindowAct::Write(_)) => {
                Ok(Err(PARTLY_WRITTEN))
            }
            (Err(error), _) => error.told(),
        }
    }

    /// Demande un accord pour `act`, puis reprend la main dans la fenêtre. Un refus termine la tâche.
    async fn agree(&mut self, act: &WindowAct, target: &Target) -> Result<(), Stop> {
        let element = described(target);
        let app = place_of(&self.app.name, target);
        let (detail, place) = match act {
            WindowAct::Click { .. } | WindowAct::Scroll { .. } => (element, app),
            WindowAct::Press(press) => (key_name(*press), format!("{app} : {element}")),
            WindowAct::Write(text) => (text.clone(), format!("{app} : {element}")),
        };
        let text = ConfirmationText {
            action: act.question(),
            detail,
            place: Some(place),
            // Un clic sur « Enregistrer » ou « Envoyer » vaut pour ce texte : l'utilisateur doit le voir.
            replaced: (!self.written.is_empty()).then(|| self.written.trim_end().to_owned()),
        };
        if self.ask_user(text, CallReason::Sensitive).await? {
            self.written.clear();
            self.still_allowed().await?;
            return self.take_over().await;
        }
        let rejected = Some(UserResponse::Rejected);
        self.record(
            act.audited_name(),
            Decision::Confirm,
            rejected,
            ActionOutcome::NotRun,
        )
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
        // Un geste fait pour arrêter la tâche ne doit pas se perdre dans une question.
        self.in_window(|window| window.check())
            .await?
            .map_err(PilotError::ending)?;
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
    pub(super) async fn record(
        &self,
        tool: &'static str,
        decision: Decision,
        user_response: Option<UserResponse>,
        outcome: ActionOutcome,
    ) -> Result<(), Stop> {
        let entry = AuditEntry {
            tool,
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
            is_adjustable: false,
            value: None,
            in_browser: false,
            part: None,
        }
    }

    #[test]
    fn should_name_button_when_icon_repeats_or_lacks_a_name() {
        // Act
        let texts = [
            described(&target(&["", "Envoyer"])),
            described(&target(&["Envoyer", "Envoyer"])),
            described(&target(&[" "])),
        ];

        // Assert
        assert_eq!(texts, ["Envoyer", "Envoyer", UNNAMED]);
    }

    #[test]
    fn should_show_button_first_when_its_content_is_long() {
        // Act
        let text = described(&target(&[&"a".repeat(5_000), "Supprimer\ntout"]));

        // Assert
        assert!(text.starts_with("Supprimer tout — aaa"));
        assert!(text.ends_with("(nom coupé)"));
    }

    #[test]
    fn should_show_where_link_leads_when_its_address_is_readable() {
        // Arrange
        let mut link = target(&["Ma banque"]);
        link.kind = TargetKind::Link;
        link.value = Some("https://piege.fr/a".to_owned());
        link.part = Some(BrowserPart::Page(vec!["https://exemple.com/".to_owned()]));

        // Act
        let shown = (described(&link), place_of("Edge", &link));

        // Assert
        assert_eq!(
            shown,
            (
                "Ma banque → piege.fr".to_owned(),
                "Edge (exemple.com)".to_owned()
            )
        );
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
}
