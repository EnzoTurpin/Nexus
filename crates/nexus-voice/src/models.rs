//! Modèles de voix : téléchargés une fois, à la demande de l'utilisateur, depuis une version figée,
//! et acceptés seulement si leur empreinte est celle attendue.

use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;

use crate::error::VoiceError;

/// Fichier d'un modèle : sa taille et son empreinte exactes.
#[derive(Debug, Clone, Copy)]
pub struct ModelFile {
    /// Nom sur le disque et à la source.
    pub name: &'static str,
    /// Taille en octets.
    pub size: u64,
    /// Empreinte SHA-256, en hexadécimal.
    pub sha256: &'static str,
}

/// Dossier des modèles de l'écoute, sous celui de NEXUS.
const LISTENING_FOLDER: &str = "parakeet-tdt-0.6b-v3-int8";

/// Version figée de Parakeet TDT 0.6B v3 (NVIDIA, CC-BY-4.0) convertie pour sherpa-onnx.
const LISTENING_SOURCE: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0";

const LISTENING_FILES: &[ModelFile] = &[
    ModelFile {
        name: "tokens.txt",
        size: 93_939,
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    },
    ModelFile {
        name: "joiner.int8.onnx",
        size: 6_355_277,
        sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
    },
    ModelFile {
        name: "decoder.int8.onnx",
        size: 11_845_274,
        sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
    },
    ModelFile {
        name: "encoder.int8.onnx",
        size: 653_312_901,
        sha256: "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8",
    },
];

/// Délai pour joindre la source, puis entre deux morceaux reçus.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Modèles attendus dans un dossier, et leur source.
pub struct ModelStore {
    folder: PathBuf,
    source: String,
    files: &'static [ModelFile],
    /// Faux seulement dans les tests, qui téléchargent depuis un serveur local.
    https_only: bool,
}

impl ModelStore {
    /// Modèles de l'écoute, rangés sous `root`.
    #[must_use]
    pub fn listening(root: &Path) -> Self {
        Self {
            folder: root.join(LISTENING_FOLDER),
            source: LISTENING_SOURCE.to_owned(),
            files: LISTENING_FILES,
            https_only: true,
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Taille totale à télécharger, en octets.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Vrai si tous les fichiers sont là avec leur taille. L'empreinte, plus lente, se vérifie au
    /// téléchargement puis à chaque chargement.
    #[must_use]
    pub fn is_installed(&self) -> bool {
        self.files.iter().all(|file| self.is_present(file))
    }

    fn is_present(&self, file: &ModelFile) -> bool {
        fs::metadata(self.folder.join(file.name))
            .is_ok_and(|found| found.is_file() && found.len() == file.size)
    }

    /// Relit chaque fichier et compare son empreinte. Un fichier modifié est retiré, pour être
    /// proposé de nouveau au téléchargement.
    ///
    /// # Errors
    ///
    /// [`VoiceError::ModelsMissing`] si un fichier manque ou a changé.
    pub fn verify(&self) -> Result<(), VoiceError> {
        for file in self.files {
            let path = self.folder.join(file.name);
            let found = sha256_of(&path).map_err(|error| {
                tracing::warn!(file = file.name, kind = ?error.kind(), "modèle illisible");
                VoiceError::ModelsMissing
            })?;
            if found != file.sha256 {
                tracing::error!(file = file.name, "modèle modifié : retiré");
                remove(&path);
                return Err(VoiceError::ModelsMissing);
            }
        }
        Ok(())
    }

    /// Télécharge les fichiers absents. `progress` reçoit le total d'octets déjà là.
    ///
    /// # Errors
    ///
    /// [`VoiceError::Download`], [`VoiceError::Disk`], ou [`VoiceError::Cancelled`] après
    /// `cancel` ; les fichiers déjà complets sont gardés.
    pub async fn install(
        &self,
        progress: &(dyn Fn(u64) + Send + Sync),
        cancel: &CancellationToken,
    ) -> Result<(), VoiceError> {
        fs::create_dir_all(&self.folder).map_err(|error| disk(&error))?;
        let client = reqwest::Client::builder()
            .https_only(self.https_only)
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .map_err(|error| network(&error))?;
        let mut done = 0;
        for file in self.files {
            if !self.is_present(file) {
                let partial = self.folder.join(format!("{}.part", file.name));
                let received = |bytes| progress(done + bytes);
                let fetched = tokio::select! {
                    biased;
                    () = cancel.cancelled() => Err(VoiceError::Cancelled),
                    fetched = self.fetch(&client, file, &partial, &received) => fetched,
                };
                if let Err(error) = fetched {
                    remove(&partial);
                    return Err(error);
                }
                fs::rename(&partial, self.folder.join(file.name)).map_err(|error| disk(&error))?;
            }
            done += file.size;
            progress(done);
        }
        tracing::info!("modèles de voix installés");
        Ok(())
    }

    /// Télécharge `file` dans `partial` et vérifie sa taille et son empreinte.
    async fn fetch(
        &self,
        client: &reqwest::Client,
        file: &ModelFile,
        partial: &Path,
        received: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), VoiceError> {
        let mut response = client
            .get(format!("{}/{}", self.source, file.name))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| network(&error))?;
        // Créé neuf : un lien posé à cet endroit ne ferait pas écraser un autre fichier.
        remove(partial);
        let mut output = File::create_new(partial).map_err(|error| disk(&error))?;
        let mut hasher = Sha256::new();
        let mut size = 0;
        while let Some(chunk) = response.chunk().await.map_err(|error| network(&error))? {
            size += chunk.len() as u64;
            // Une source qui envoie plus que prévu ne remplit pas le disque.
            if size > file.size {
                break;
            }
            hasher.update(&chunk);
            output.write_all(&chunk).map_err(|error| disk(&error))?;
            received(size);
        }
        if size != file.size || hex(&hasher.finalize()) != file.sha256 {
            tracing::error!(file = file.name, size, "modèle reçu différent de l'attendu");
            return Err(VoiceError::Download);
        }
        output.sync_all().map_err(|error| disk(&error))
    }
}

fn sha256_of(path: &Path) -> io::Result<String> {
    let mut input = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(buffer.get(..read).unwrap_or_default());
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Retire un fichier de modèle refusé ou incomplet.
fn remove(path: &Path) {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            tracing::warn!(kind = ?error.kind(), "modèle refusé non retiré");
        }
        _ => {}
    }
}

/// Ne garde que la nature de l'erreur : son texte peut citer un chemin de l'utilisateur.
fn disk(error: &io::Error) -> VoiceError {
    tracing::warn!(kind = ?error.kind(), "modèle non enregistré");
    VoiceError::Disk
}

fn network(error: &reqwest::Error) -> VoiceError {
    let status = error.status().map(|status| status.as_u16());
    tracing::warn!(
        status,
        timeout = error.is_timeout(),
        "modèle non téléchargé"
    );
    VoiceError::Download
}

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;
