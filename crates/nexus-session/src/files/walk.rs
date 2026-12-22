//! Parcours des dossiers autorisés. Les raccourcis de dossier (jonctions, liens) ne sont jamais
//! suivis, et ce que le filtre refuse n'est ni montré ni ouvert.

use std::collections::VecDeque;
use std::fs::Metadata;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use nexus_agent::{CancellationToken, FilePlace, FoundFiles, FoundPlace, folded};

use crate::folder_filter::accepted;

/// Éléments lus par recherche ou par liste : borne leur durée sur un très gros dossier.
const MAX_VISITED: usize = 50_000;
/// Résultats gardés : au-delà, une recherche plus précise est nécessaire.
const MAX_FOUND: usize = 51;

/// Attributs « caché » et « système » de Windows (`desktop.ini`, fichiers temporaires d'Office).
const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;

/// Élément visible d'un dossier.
pub(super) struct Child {
    pub(super) name: String,
    pub(super) path: PathBuf,
    /// Chemin sans le préfixe `\\?\`.
    pub(super) ordinary: String,
    pub(super) metadata: Metadata,
}

pub(super) struct Children {
    pub(super) items: Vec<Child>,
    /// Faux si le disque n'a pas donné tous les éléments.
    pub(super) is_complete: bool,
}

/// Ce qui borne une lecture de dossiers.
pub(super) struct Limits<'a> {
    pub(super) protected: &'a [PathBuf],
    cancel: &'a CancellationToken,
    visited: usize,
}

impl<'a> Limits<'a> {
    pub(super) const fn new(protected: &'a [PathBuf], cancel: &'a CancellationToken) -> Self {
        Self {
            protected,
            cancel,
            visited: 0,
        }
    }

    fn is_over(&self) -> bool {
        self.visited >= MAX_VISITED || self.cancel.is_cancelled()
    }
}

/// Attributs d'un fichier ou d'un dossier que Windows cache.
pub(super) fn is_hidden(metadata: &Metadata) -> bool {
    metadata.file_attributes() & HIDDEN_OR_SYSTEM != 0
}

/// Éléments visibles de `folder`, déjà résolu.
pub(super) fn children(folder: &Path, limits: &mut Limits<'_>) -> std::io::Result<Children> {
    let mut children = Children {
        items: Vec::new(),
        is_complete: true,
    };
    for item in std::fs::read_dir(folder)? {
        if limits.is_over() {
            children.is_complete = false;
            break;
        }
        limits.visited += 1;
        // `metadata` d'un élément de liste décrit le lien lui-même, sans le suivre.
        let read = item.and_then(|item| Ok((item.path(), item.metadata()?)));
        let (path, metadata) = match read {
            Ok(read) => read,
            Err(error) => {
                tracing::debug!(kind = ?error.kind(), "élément illisible");
                children.is_complete = false;
                continue;
            }
        };
        let is_visible = !metadata.is_symlink() && !is_hidden(&metadata);
        let name = path.file_name().and_then(|name| name.to_str());
        if let (true, Some(name), Some(ordinary)) =
            (is_visible, name, accepted(&path, limits.protected))
        {
            children.items.push(Child {
                name: name.to_owned(),
                ordinary,
                metadata,
                path,
            });
        }
    }
    Ok(children)
}

/// Recherche par nom, du dossier vers ses sous-dossiers les plus profonds.
pub(super) struct Walk<'a> {
    words: &'a [String],
    limits: Limits<'a>,
    found: FoundFiles,
}

impl<'a> Walk<'a> {
    pub(super) const fn new(words: &'a [String], limits: Limits<'a>) -> Self {
        Self {
            words,
            limits,
            found: FoundFiles {
                places: Vec::new(),
                is_complete: true,
            },
        }
    }

    /// Un dossier n'a pas pu être parcouru.
    pub(super) const fn skip(&mut self) {
        self.found.is_complete = false;
    }

    pub(super) fn visit(&mut self, root: FilePlace, resolved: PathBuf) {
        let mut waiting = VecDeque::from([(root, resolved)]);
        while let Some((place, folder)) = waiting.pop_front() {
            if self.is_over() {
                self.skip();
                return;
            }
            match children(&folder, &mut self.limits) {
                Ok(children) => {
                    self.found.is_complete &= children.is_complete;
                    for child in children.items {
                        self.examine(&place, child, &mut waiting);
                    }
                }
                Err(error) => {
                    tracing::debug!(kind = ?error.kind(), "dossier non parcouru");
                    self.skip();
                }
            }
        }
    }

    pub(super) fn finish(self) -> FoundFiles {
        self.found
    }

    fn is_over(&self) -> bool {
        self.limits.is_over() || self.found.places.len() >= MAX_FOUND
    }

    fn examine(
        &mut self,
        parent: &FilePlace,
        child: Child,
        waiting: &mut VecDeque<(FilePlace, PathBuf)>,
    ) {
        let name = folded(&child.name);
        let is_match = self.words.iter().all(|word| name.contains(word));
        let is_folder = child.metadata.is_dir();
        if !is_match && !is_folder {
            return;
        }
        let mut place = parent.clone();
        place.inside.push(child.name);
        if is_match && self.found.places.len() < MAX_FOUND {
            self.found.places.push(FoundPlace {
                place: place.clone(),
                is_folder,
            });
        }
        if is_folder {
            waiting.push_back((place, child.path));
        }
    }
}
