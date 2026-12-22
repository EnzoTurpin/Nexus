//! Lister un dossier autorisé.

use std::sync::Arc;

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel, paris_time};
use nexus_storage::ProfileStore;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{
    MAX_PATH_CHARS, TOO_LONG, UNTRUSTED_NAMES, checked_number, checked_text, file_error, on_disk,
    parse, place, roots, still_allowed,
};
use crate::confirmation::ConfirmationText;
use crate::files::{FileEntry, FileLibrary, FolderContent};
use crate::tools::{BoxFuture, PreparedCall, Tool, ToolContext, ToolError};

const PAGE_SIZE: usize = 50;
const MAX_LISTS_PER_TURN: usize = 10;

pub(super) struct ListFolder(pub(super) Arc<dyn FileLibrary>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    path: String,
    page: usize,
}

struct Listing {
    files: Arc<dyn FileLibrary>,
    /// Vide pour la liste des dossiers autorisés.
    path: String,
    page: usize,
    /// Résultat lu par `gather`.
    result: Value,
}

impl Tool for ListFolder {
    fn name(&self) -> &'static str {
        "list_folder"
    }

    fn description(&self) -> &'static str {
        "Liste un dossier que le profil autorise : dossiers d'abord, puis fichiers par nom, avec \
         leur taille en octets, leur date de modification à Paris et si NEXUS peut les lire. Un \
         chemin vide donne les dossiers autorisés ; les autres chemins commencent par le nom de \
         l'un d'eux, avec son numéro, par exemple « Documents#1/Factures » ; ne montre pas ce \
         numéro à l'utilisateur. Rend 50 éléments par page ; complet \
         vaut faux si le disque n'a pas tout donné. Les fichiers cachés et les raccourcis de dossier ne \
         sont pas listés. Pour trouver un fichier dont tu connais une partie du nom, préfère search_files."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Chemin du dossier, ou texte vide pour les dossiers autorisés."
                },
                "page": { "type": "integer", "description": "Page voulue, à partir de 1." }
            },
            "required": ["path", "page"],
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
        Some(MAX_LISTS_PER_TURN)
    }

    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
        let input: Input = parse(input)?;
        let path = if input.path.trim().is_empty() {
            String::new()
        } else {
            checked_text(&input.path, MAX_PATH_CHARS, TOO_LONG)?
        };
        Ok(Box::new(Listing {
            files: Arc::clone(&self.0),
            path,
            page: checked_number(input.page)?,
            result: Value::Null,
        }))
    }
}

impl PreparedCall for Listing {
    fn summary<'a>(
        &'a mut self,
        _context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            Ok(ConfirmationText {
                action: "tools.files.list",
                detail: self.path.clone(),
                place: None,
                replaced: None,
            })
        })
    }

    fn gather<'a>(&'a mut self, context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async move {
            let roots = roots(context).await?;
            if self.path.is_empty() {
                let labels: Vec<String> = roots.into_iter().map(|root| root.label).collect();
                self.result = json!({ "note": UNTRUSTED_NAMES, "dossiers_autorises": labels });
                return Ok(());
            }
            let place = place(roots, &self.path)?;
            let files = Arc::clone(&self.files);
            let used = vec![place.folder.clone()];
            // L'arrêt d'urgence abandonne ce futur : la garde arrête alors la lecture du disque.
            let cancel = CancellationToken::new();
            let _stops_reading = cancel.clone().drop_guard();
            let content = on_disk(move || files.list(&place, &cancel)).await?;
            still_allowed(context, used).await?;
            self.result = page_json(&content.map_err(file_error)?, self.page);
            Ok(())
        })
    }

    fn execute(
        self: Box<Self>,
        _store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        Ok(self.result.to_string())
    }
}

fn page_json(content: &FolderContent, page: usize) -> Value {
    let entries = &content.entries;
    let shown: Vec<Value> = entries
        .iter()
        .skip((page - 1).saturating_mul(PAGE_SIZE))
        .take(PAGE_SIZE)
        .map(entry_json)
        .collect();
    json!({
        "note": UNTRUSTED_NAMES,
        "total": entries.len(),
        "page": page,
        "pages": entries.len().div_ceil(PAGE_SIZE).max(1),
        "elements": shown,
        "complet": content.is_complete,
    })
}

fn entry_json(entry: &FileEntry) -> Value {
    let modified = entry
        .modified
        .map(|instant| paris_time(instant).strftime("%Y-%m-%d %H:%M").to_string());
    if entry.is_folder {
        return json!({ "dossier": entry.name, "modifie": modified });
    }
    json!({
        "fichier": entry.name,
        "octets": entry.size,
        "modifie": modified,
        "lisible": entry.is_readable,
    })
}
