//! Accès au web (ADR-0019), par des requêtes à part qui ne contiennent jamais la conversation. Un petit
//! modèle cherche ou lit une page, et en rend un résumé.

use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaMessageParam, BetaOutputConfig, BetaToolUnion, MessageCreateParams,
};
use anthropic::types::messages::Model;

use crate::error::AgentError;
use crate::side::{SideRequests, is_answered};

pub(crate) mod address;
mod page;
mod search;

pub(crate) use page::PageFailure;

/// Modèle qui lit les résultats : quarante fois moins cher que le modèle principal.
const WEB_MODEL: Model = Model::ClaudeHaiku5_5;
const MAX_TOKENS: i64 = 4_000;

/// Page citée par la recherche.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WebSource {
    pub(crate) title: String,
    pub(crate) url: String,
}

/// Ce que la recherche a donné. Le sujet cherché est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WebFindings {
    pub(crate) summary: String,
    pub(crate) sources: Vec<WebSource>,
}

impl SideRequests {
    /// Cherche `query` sur le web.
    pub(crate) async fn search(&self, query: &str) -> Result<WebFindings, AgentError> {
        search::findings(&self.ask(search::request(query), &WEB_MODEL).await?)
    }

    /// Lit la page `url` pour répondre à `question`. L'appelant a vérifié d'où vient l'adresse.
    pub(crate) async fn read_page(&self, url: &str, question: &str) -> Result<String, PageFailure> {
        let request = page::request(url, question);
        page::reading(&self.ask(request, &WEB_MODEL).await?, url)
    }
}

/// Requête à part : `text` est son seul message, et `tool` son seul outil.
fn request(
    text: &str,
    instructions: String,
    tool: impl Into<BetaToolUnion>,
) -> MessageCreateParams {
    MessageCreateParams::new(WEB_MODEL, [BetaMessageParam::user(text)], MAX_TOKENS)
        .system(instructions)
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low))
        .tools([tool.into()])
}
