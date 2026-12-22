//! Banc d'essai des fichiers, sur un vrai dossier placé dans `target` : le dossier temporaire de
//! Windows est dans `AppData`, que le filtre refuse partout.

use std::fs;
use std::process::Command;

use nexus_documents::DocumentKind;
use nexus_storage::AllowedFolder;
use tempfile::TempDir;

use super::*;
use crate::folder_filter::ordinary;
use crate::folders::FolderSystemError;

/// Chemins réels du PC ; `protected` est refusé comme le dossier de NEXUS.
#[derive(Default)]
pub(super) struct RealDisk {
    pub(super) protected: Vec<PathBuf>,
}

impl FolderSystem for RealDisk {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        Ok(None)
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        fs::canonicalize(path).map_err(|_| FolderSystemError)
    }

    fn protected(&self) -> Vec<PathBuf> {
        self.protected.clone()
    }
}

/// Vraies opérations de Windows, sauf la corbeille : un dossier `corbeille` à côté de `Documents`.
pub(super) struct TestDisk;

impl DiskSystem for TestDisk {
    fn opened(&self, file: &File) -> std::io::Result<OpenedPath> {
        let opened = nexus_windows::opened_file(file)?;
        Ok(OpenedPath {
            path: opened.path,
            links: opened.links,
        })
    }

    fn hold_folder(&self, path: &Path) -> std::io::Result<File> {
        nexus_windows::hold_folder(path)
    }

    fn open_alone(&self, path: &Path) -> std::io::Result<File> {
        nexus_windows::open_alone(path)
    }

    fn move_without_replacing(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        nexus_windows::move_without_replacing(from, to)
    }

    fn recycle(&self, path: &str, _cancel: &CancellationToken) -> Result<(), FileError> {
        let (root, _inside) = path.split_once(r"\Documents\").ok_or(FileError::NotFound)?;
        fs::rename(path, format!(r"{root}\corbeille")).map_err(|_| FileError::Unavailable)
    }
}

/// Rend le format demandé et le contenu reçu, sauf si la lecture est annulée.
pub(super) struct TestReader;

impl DocumentReader for TestReader {
    fn text(
        &self,
        kind: DocumentKind,
        document: Vec<u8>,
        cancel: &CancellationToken,
    ) -> Result<String, FileError> {
        if cancel.is_cancelled() {
            return Err(FileError::Cancelled);
        }
        let content = String::from_utf8(document).map_err(|_| FileError::Damaged)?;
        Ok(format!("{} : {content}", kind.name()))
    }
}

/// Dossier autorisé `Documents`, à côté d'un dossier `ailleurs` qui ne l'est pas.
pub(super) struct Fixture {
    pub(super) dir: TempDir,
    pub(super) folder: AllowedFolder,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        fs::create_dir_all(&target).expect("dossier target");
        let dir = tempfile::Builder::new()
            .prefix("essai-fichiers-")
            .tempdir_in(target)
            .expect("dossier d'essai");
        fs::create_dir(dir.path().join("Documents")).expect("dossier autorisé");
        fs::create_dir(dir.path().join("ailleurs")).expect("dossier voisin");
        let real = fs::canonicalize(dir.path().join("Documents")).expect("chemin réel");
        let path = ordinary(&real).expect("chemin lisible");
        Self {
            dir,
            folder: AllowedFolder { id: 1, path },
        }
    }

    /// Écrit `text` dans `path`, à partir du dossier d'essai.
    pub(super) fn write(&self, path: &str, text: &str) {
        let path = self.dir.path().join(path);
        fs::create_dir_all(path.parent().expect("dossier parent")).expect("dossiers créés");
        fs::write(path, text).expect("fichier écrit");
    }

    /// Crée une jonction de `link` vers `target`, comme le ferait un raccourci piégé.
    pub(super) fn junction(&self, link: &str, target: &str) {
        let root = fs::canonicalize(self.dir.path()).expect("chemin réel");
        let root = PathBuf::from(ordinary(&root).expect("chemin lisible"));
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([root.join(link), root.join(target)])
            .output()
            .expect("commande lancée");
        assert!(made.status.success(), "jonction créée");
    }

    /// Cache `name`, dans le dossier autorisé.
    pub(super) fn hide(&self, name: &str) {
        let hidden = self.dir.path().join("Documents").join(name);
        let set = Command::new("attrib").arg("+h").arg(hidden).status();
        assert!(set.is_ok_and(|status| status.success()), "attribut posé");
    }

    pub(super) fn library() -> Arc<dyn FileLibrary> {
        file_library(
            Arc::new(RealDisk::default()),
            Arc::new(TestDisk),
            Arc::new(TestReader),
        )
    }

    /// Chemin de `path`, à partir du dossier d'essai.
    pub(super) fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    /// Chemin complet du dossier autorisé.
    pub(super) fn root(&self) -> &str {
        &self.folder.path
    }

    pub(super) fn check(&self, change: &FileChange) -> Result<CheckedChange, FileError> {
        Fixture::library().check(change)
    }

    pub(super) fn apply(
        &self,
        change: &FileChange,
        shown: &CheckedChange,
        cancel: &CancellationToken,
    ) -> Result<(), FileError> {
        Fixture::library().apply(change, shown, cancel)
    }

    pub(super) fn place(&self, inside: &[&str]) -> FilePlace {
        FilePlace {
            folder: self.folder.clone(),
            inside: inside.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    pub(super) fn read(&self, inside: &[&str]) -> Result<String, FileError> {
        self.read_until(inside, &CancellationToken::new())
    }

    pub(super) fn read_until(
        &self,
        inside: &[&str],
        cancel: &CancellationToken,
    ) -> Result<String, FileError> {
        Fixture::library().read(&self.place(inside), cancel)
    }

    pub(super) fn names(&self, inside: &[&str]) -> Vec<String> {
        let entries = Fixture::library().list(&self.place(inside), &CancellationToken::new());
        let content = entries.unwrap_or_else(|error| panic!("liste lue : {error}"));
        content
            .entries
            .into_iter()
            .map(|entry| entry.name)
            .collect()
    }

    pub(super) fn search(&self, words: &[&str]) -> FoundFiles {
        self.search_until(words, &CancellationToken::new())
    }

    pub(super) fn search_until(&self, words: &[&str], cancel: &CancellationToken) -> FoundFiles {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        let folders = [self.folder.clone()];
        Fixture::library().search(&folders, &words, cancel)
    }
}
