//! Site où se déroule une tâche dans un navigateur (ADR-0023, D7) : lu avant chaque image et chaque geste. Un
//! nouveau site demande un accord, une adresse illisible ou un site refusé arrêtent la tâche.

use std::sync::Arc;
use std::time::Duration;

use nexus_core::Decision;
use nexus_storage::{ActionOutcome, UserResponse};
use tokio_util::sync::CancellationToken;

use super::calls::in_window;
use super::pilot::{CallReason, PilotError, PilotedWindow};
use super::rules::BrowserPart;
use super::sites::{is_refused, shown, site_name};
use super::task::{Stop, Task};
use crate::confirmation::ConfirmationText;
use crate::tools::ToolContext;

/// Lectures de l'adresse avant de renoncer : une page qui se charge n'en a pas encore.
const MAX_READS: usize = 10;
const BETWEEN_READS: Duration = Duration::from_millis(400);

/// Nom, dans le journal, de l'accord donné pour un site.
const AUDITED: &str = "use_application.visit";

const NO_ADDRESS: &str = "NEXUS n'a pas pu lire l'adresse de la page, ou ce n'est pas celle d'un site \
     d'Internet : il n'agit pas dans une page qu'il ne reconnaît pas. Un volet du navigateur ouvert à côté de la page \
     peut en être la cause.";
const REFUSED_SITE: &str = "Cette page est celle d'une banque, d'un site de paiement ou d'un site que \
     l'utilisateur refuse : NEXUS n'y agit jamais. Ne cherche pas à contourner ce choix.";
const REJECTED: &str = "La tâche a mené à un autre site, et l'utilisateur ne l'a pas accepté.";

/// Sites affichés dans `window`, s'il s'agit d'un navigateur.
pub(crate) async fn displayed(
    window: &Arc<dyn PilotedWindow>,
    cancel: &CancellationToken,
) -> Result<Option<Vec<String>>, Stop> {
    for _ in 0..MAX_READS {
        match in_window(window, |window| window.pages()).await? {
            Ok(None) => return Ok(None),
            Ok(Some(pages)) => {
                if let Some(sites) = shown(&pages) {
                    return Ok(Some(sites));
                }
            }
            Err(PilotError::Unavailable) => {}
            Err(error) => return Err(error.ending()),
        }
        tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(Stop::Cancelled),
            () = tokio::time::sleep(BETWEEN_READS) => {}
        }
    }
    Err(Stop::Ended(NO_ADDRESS))
}

/// Sites que le profil refuse en plus de ceux que NEXUS refuse toujours.
pub(super) async fn added_sites(context: &ToolContext) -> Result<Vec<String>, Stop> {
    let sites = context.store.run(|store| store.refused_sites()).await;
    sites.map_err(Stop::internal)
}

/// Arrête tout si l'un des `sites` est refusé.
pub(crate) async fn refuse_banks(context: &ToolContext, sites: &[String]) -> Result<(), Stop> {
    let added = added_sites(context).await?;
    if sites.iter().any(|site| is_refused(site, &added)) {
        return Err(Stop::Ended(REFUSED_SITE));
    }
    Ok(())
}

impl Task<'_> {
    /// Vérifie le site affiché, et demande un accord s'il est nouveau. Vrai si l'utilisateur vient d'en
    /// accepter un : ce que Claude a vu avant n'est plus à l'écran.
    pub(super) async fn visit(&mut self) -> Result<bool, Stop> {
        if self.app.sites.is_none() {
            return Ok(false);
        }
        self.settle().await?;
        let new = self.new_sites().await?;
        for site in &new {
            self.accept(site).await?;
        }
        Ok(!new.is_empty())
    }

    /// Sites affichés que l'utilisateur n'a pas encore acceptés pour cette tâche.
    pub(super) async fn new_sites(&self) -> Result<Vec<String>, Stop> {
        let Some(known) = &self.app.sites else {
            return Ok(Vec::new());
        };
        let shown = displayed(&self.window, &self.context.side.cancel).await?;
        // Le programme de la fenêtre ne change pas : sans adresse, quelque chose ne va pas.
        let shown = shown.ok_or(Stop::Ended(NO_ADDRESS))?;
        refuse_banks(self.context, &shown).await?;
        Ok(shown
            .into_iter()
            .filter(|site| !known.contains(site))
            .collect())
    }

    /// Vrai si un élément est hors d'une page, ou dans une page d'un site accepté : elle a pu changer depuis
    /// que son adresse a été lue.
    pub(super) fn knows(&self, part: Option<&BrowserPart>) -> bool {
        let (Some(BrowserPart::Page(pages)), Some(known)) = (part, &self.app.sites) else {
            return true;
        };
        // Sans nom, ce n'est pas un site : les règles décident.
        pages
            .last()
            .and_then(|page| site_name(page))
            .is_none_or(|site| known.contains(&site))
    }

    async fn accept(&mut self, site: &str) -> Result<(), Stop> {
        let text = ConfirmationText {
            action: "tools.control.visit",
            detail: site.to_owned(),
            place: Some(self.app.name.clone()),
            replaced: None,
        };
        let is_accepted = self.ask_user(text, CallReason::Sensitive).await?;
        let (response, outcome) = if is_accepted {
            (UserResponse::Approved, ActionOutcome::Succeeded)
        } else {
            (UserResponse::Rejected, ActionOutcome::NotRun)
        };
        self.record(AUDITED, Decision::Confirm, Some(response), outcome)
            .await?;
        if !is_accepted {
            return Err(Stop::Ended(REJECTED));
        }
        if let Some(known) = &mut self.app.sites {
            known.insert(site.to_owned());
        }
        self.still_allowed().await?;
        self.take_over().await
    }
}
