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

/// Dossier des modèles de la parole.
const SPEAKING_FOLDER: &str = "supertonic-3-int8";

/// Version figée de Supertonic 3 (Supertone, OpenRAIL-M) convertie pour sherpa-onnx.
const SPEAKING_SOURCE: &str = "https://huggingface.co/csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11/resolve/cca5a0e6c96e1d2c720986bf7e75fcc81dee3ae4";

const SPEAKING_FILES: &[ModelFile] = &[
    ModelFile {
        name: "tts.json",
        size: 8_253,
        sha256: "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09",
    },
    ModelFile {
        name: "unicode_indexer.bin",
        size: 262_144,
        sha256: "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30",
    },
    ModelFile {
        name: "voice.bin",
        size: 517_168,
        sha256: "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8",
    },
    ModelFile {
        name: "duration_predictor.int8.onnx",
        size: 3_700_147,
        sha256: "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db",
    },
    ModelFile {
        name: "vocoder.int8.onnx",
        size: 25_991_073,
        sha256: "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152",
    },
    ModelFile {
        name: "text_encoder.int8.onnx",
        size: 36_416_150,
        sha256: "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff",
    },
    ModelFile {
        name: "vector_estimator.int8.onnx",
        size: 78_400_833,
        sha256: "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd",
    },
];

/// Dossier du détecteur de parole Silero (MIT), utile au seul appel « Nexus ».
const WAKING_FOLDER: &str = "silero-vad";

/// Version figée de la source : son contenu ne peut pas changer.
const WAKING_SOURCE: &str =
    "https://huggingface.co/csukuangfj/vad/resolve/fba88cd2e921609e7675c3aaf51e0b9b295da4bc";

const WAKING_FILES: &[ModelFile] = &[ModelFile {
    name: "silero_vad.onnx",
    size: 1_807_522,
    sha256: "a35ebf52fd3ce5f1469b2a36158dba761bc47b973ea3382b3186ca15b1f5af28",
}];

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

    /// Modèles de la parole, rangés sous `root`.
    #[must_use]
    pub fn speaking(root: &Path) -> Self {
        Self {
            folder: root.join(SPEAKING_FOLDER),
            source: SPEAKING_SOURCE.to_owned(),
            files: SPEAKING_FILES,
            https_only: true,
        }
    }

    /// Détecteur de parole de l'appel « Nexus », rangé sous `root`.
    #[must_use]
    pub fn waking(root: &Path) -> Self {
        Self {
            folder: root.join(WAKING_FOLDER),
            source: WAKING_SOURCE.to_owned(),
            files: WAKING_FILES,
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

    /// Octets qu'il reste à télécharger.
    #[must_use]
    pub fn missing_bytes(&self) -> u64 {
        let absent = self.files.iter().filter(|file| !self.is_present(file));
        absent.map(|file| file.size).sum()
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
