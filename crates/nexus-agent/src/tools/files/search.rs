//! Chercher un fichier par son nom dans les dossiers autorisés.

use std::sync::Arc;

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use nexus_storage::ProfileStore;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{
    MAX_PATH_CHARS, Root, TOO_LONG, UNTRUSTED_NAMES, checked_text, folded, on_disk, parse, roots,
    still_allowed,
};
use crate::confirmation::ConfirmationText;
use crate::files::{FileLibrary, FoundPlace};
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

const MAX_RESULTS: usize = 50;
const MAX_SEARCHES_PER_TURN: usize = 5;
/// Une seule lettre rendrait presque tout.
const MIN_QUERY_CHARS: usize = 2;

pub(super) struct SearchFiles(pub(super) Arc<dyn FileLibrary>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    query: String,
}

struct Search {
    files: Arc<dyn FileLibrary>,
    query: String,
    /// Chemins trouvés par `gather`.
    found: Vec<String>,
    is_complete: bool,
}

impl Tool for SearchFiles {
    fn name(&self) -> &'static str {
        "search_files"
    }

    fn description(&self) -> &'static str {
        "Cherche, dans tous les dossiers que le profil autorise et leurs sous-dossiers, les \
         fichiers et dossiers dont le nom contient tous les mots donnés, sans tenir compte des \
         accents ni de la casse. Ne cherche pas dans le contenu. Rend au plus 50 chemins, à \
         donner tels quels à read_file, ou à list_folder s'ils finissent par « / » ; complet vaut faux si tout n'a pas été \
         parcouru ou s'il y a d'autres résultats. 5 recherches par message : essaie un mot plus \
         court si rien ne correspond."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Mots du nom à chercher, par exemple « facture edf »."
                }
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }

    fn risk(&self) -> RiskLevel {
        RiskLevel::Read
    }

    fn capability(&self) -> Capability {
        Capability::Files
    }

    fn per_turn_limit(&self) -> Option<usize> {
        Some(MAX_SEARCHES_PER_TURN)
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        let query = checked_text(&input.query, MAX_PATH_CHARS, TOO_LONG)?;
        if query.chars().count() < MIN_QUERY_CHARS {
            return Err(ToolError::InvalidInput(
                "la recherche doit avoir au moins 2 caractères",
            ));
        }
        Ok(Box::new(Search {
            files: Arc::clone(&self.0),
            query,
            found: Vec::new(),
            is_complete: false,
        }))
    }
}

impl PreparedCall for Search {
    fn summary<'a>(
        &'a mut self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            Ok(ConfirmationText {
                action: "tools.files.search",
                detail: self.query.clone(),
                place: None,
                replaced: None,
            })
        })
    }

    fn gather<'a>(&'a mut self, context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async move {
            let roots = roots(context).await?;
            let folders: Vec<_> = roots.iter().map(|root| root.folder.clone()).collect();
            let used = folders.clone();
            let words: Vec<String> = folded(&self.query)
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            let files = Arc::clone(&self.files);
            // L'arrêt d'urgence abandonne ce futur : la garde arrête alors le parcours du disque.
            let cancel = CancellationToken::new();
            let _stops_walk = cancel.clone().drop_guard();
            let found = on_disk(move || files.search(&folders, &words, &cancel)).await?;
            still_allowed(context, used).await?;
            self.is_complete = found.is_complete && found.places.len() <= MAX_RESULTS;
            self.found = found
                .places
                .iter()
                .take(MAX_RESULTS)
                .filter_map(|found| shown_path(&roots, found))
                .collect();
            Ok(())
        })
    }

    fn execute(
        self: Box<Self>,
        _store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        Ok(json!({
            "note": UNTRUSTED_NAMES,
            "chemins": self.found,
            "complet": self.is_complete,
        })
        .to_string())
    }
}

/// Chemin donné à Claude, à partir du nom du dossier autorisé ; un dossier finit par `/`.
fn shown_path(roots: &[Root], found: &FoundPlace) -> Option<String> {
    let place = &found.place;
    let root = roots.iter().find(|root| root.folder == place.folder)?;
    let names = std::iter::once(&root.label).chain(&place.inside);
    let path = names.map(String::as_str).collect::<Vec<_>>().join("/");
    Some(if found.is_folder {
        format!("{path}/")
    } else {
        path
    })
}
