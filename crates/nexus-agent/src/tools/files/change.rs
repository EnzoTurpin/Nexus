//! Appel d'un outil qui range des fichiers : le même déroulement pour tous. Le changement est
//! vérifié, montré avec le chemin complet, revérifié après l'accord, puis exécuté.

use std::sync::Arc;

use jiff::Timestamp;
use nexus_storage::ProfileStore;
use tokio_util::sync::CancellationToken;

use super::{file_error, on_disk, place, roots, still_allowed};
use crate::confirmation::ConfirmationText;
use crate::files::{CheckedChange, FileChange, FileLibrary};
use crate::tools::{BoxFuture, PreparedCall, ToolContext, ToolError};

/// Changement tel que Claude le demande, avec ses chemins (`Documents#1/…`).
pub(super) enum Request {
    CreateFolder {
        path: String,
    },
    CreateFile {
        path: String,
        text: String,
    },
    Move {
        from: String,
        to: String,
    },
    Edit {
        path: String,
        old: String,
        new: String,
    },
    Trash {
        path: String,
    },
}

/// Changement vérifié.
#[derive(Clone, PartialEq, Eq)]
struct Ready {
    change: FileChange,
    checked: CheckedChange,
}

pub(super) struct Changing {
    files: Arc<dyn FileLibrary>,
    request: Request,
    /// Changement montré à l'utilisateur : seul celui-ci peut être fait après son accord.
    shown: Option<Ready>,
    /// Changement revérifié, à exécuter.
    target: Option<Ready>,
}

impl Changing {
    pub(super) fn boxed(files: &Arc<dyn FileLibrary>, request: Request) -> Box<dyn PreparedCall> {
        Box::new(Self {
            files: Arc::clone(files),
            request,
            shown: None,
            target: None,
        })
    }

    /// Relit les dossiers autorisés et vérifie le changement.
    async fn check(&self, context: &ToolContext) -> Result<Ready, ToolError> {
        let find = async |path: &str| place(roots(context).await?, path);
        let mut used = Vec::new();
        let change = match &self.request {
            Request::CreateFolder { path } => FileChange::CreateFolder(find(path).await?),
            Request::CreateFile { path, text } => FileChange::CreateFile {
                place: find(path).await?,
                text: text.clone(),
            },
            Request::Move { from, to } => {
                let to = find(to).await?;
                used.push(to.folder.clone());
                let from = find(from).await?;
                FileChange::Move { from, to }
            }
            Request::Edit { path, old, new } => FileChange::Edit {
                place: find(path).await?,
                old: old.clone(),
                new: new.clone(),
            },
            Request::Trash { path } => FileChange::Trash(find(path).await?),
        };
        used.push(main_place(&change).folder.clone());
        let files = Arc::clone(&self.files);
        let (change, checked) = on_disk(move || {
            let checked = files.check(&change);
            (change, checked)
        })
        .await?;
        still_allowed(context, used).await?;
        Ok(Ready {
            change,
            checked: checked.map_err(file_error)?,
        })
    }

    async fn apply(&self, cancel: &CancellationToken) -> Result<(), ToolError> {
        let Ready { change, checked } = self.target.clone().ok_or(ToolError::NotFound)?;
        let files = Arc::clone(&self.files);
        let cancel = cancel.clone();
        on_disk(move || files.apply(&change, &checked, &cancel))
            .await?
            .map_err(file_error)
    }
}

/// Élément créé, déplacé, modifié ou jeté.
const fn main_place(change: &FileChange) -> &crate::files::FilePlace {
    match change {
        FileChange::CreateFolder(place)
        | FileChange::CreateFile { place, .. }
        | FileChange::Move { from: place, .. }
        | FileChange::Edit { place, .. }
        | FileChange::Trash(place) => place,
    }
}

/// Demande montrée à l'utilisateur, avec les chemins complets relus sur le disque.
fn confirmation(ready: &Ready) -> ConfirmationText {
    let CheckedChange {
        path,
        destination,
        is_folder,
        ..
    } = ready.checked.clone();
    let about = |action, detail| ConfirmationText {
        action,
        detail,
        place: None,
        replaced: None,
    };
    match &ready.change {
        FileChange::CreateFolder(_) => about("tools.files.createFolder", path),
        FileChange::CreateFile { text, .. } => ConfirmationText {
            place: Some(path),
            ..about("tools.files.createFile", text.clone())
        },
        FileChange::Move { .. } => ConfirmationText {
            place: Some(path),
            ..about(
                if is_folder {
                    "tools.files.moveFolder"
                } else {
                    "tools.files.move"
                },
                destination.unwrap_or_default(),
            )
        },
        FileChange::Edit { old, new, .. } if old.is_empty() => ConfirmationText {
            place: Some(path),
            ..about("tools.files.append", new.clone())
        },
        FileChange::Edit { old, new, .. } => ConfirmationText {
            place: Some(path),
            replaced: Some(old.clone()),
            ..about("tools.files.edit", new.clone())
        },
        FileChange::Trash(_) if is_folder => about("tools.files.trashFolder", path),
        FileChange::Trash(_) => about("tools.files.trashFile", path),
    }
}

impl PreparedCall for Changing {
    fn summary<'a>(
        &'a mut self,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<ConfirmationText, ToolError>> {
        Box::pin(async move {
            let ready = self.check(context).await?;
            let text = confirmation(&ready);
            self.shown = Some(ready);
            Ok(text)
        })
    }

    /// L'accord a pu durer : le changement ne se fait que s'il est resté tel que montré.
    fn gather<'a>(&'a mut self, context: &'a ToolContext) -> BoxFuture<'a, Result<(), ToolError>> {
        Box::pin(async move {
            let ready = self.check(context).await?;
            if self.shown.as_ref().is_some_and(|shown| *shown != ready) {
                return Err(ToolError::Changed);
            }
            self.target = Some(ready);
            Ok(())
        })
    }

    fn outside<'a>(
        &'a self,
        cancel: &'a CancellationToken,
    ) -> Option<BoxFuture<'a, Result<(), ToolError>>> {
        Some(Box::pin(self.apply(cancel)))
    }

    /// Un dossier part à la corbeille même si personne n'attend plus : l'issue doit être connue.
    fn settles(&self) -> bool {
        true
    }

    /// Le disque a déjà changé : il ne reste qu'à le dire à Claude.
    fn execute(
        self: Box<Self>,
        _store: &mut ProfileStore,
        _now: Timestamp,
    ) -> Result<String, ToolError> {
        let done = match self.request {
            Request::CreateFolder { .. } => "Dossier créé.",
            Request::CreateFile { .. } => "Fichier créé.",
            Request::Move { .. } => "Élément déplacé ou renommé.",
            Request::Edit { .. } => "Fichier modifié.",
            Request::Trash { .. } => {
                "Élément mis à la corbeille de Windows : l'utilisateur peut l'y restaurer."
            }
        };
        Ok(done.to_owned())
    }
}
