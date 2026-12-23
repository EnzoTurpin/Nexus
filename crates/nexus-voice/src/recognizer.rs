//! Reconnaissance de la parole par Parakeet TDT 0.6B v3, sur le processeur.

use std::path::Path;

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

use crate::error::VoiceError;
use crate::models::ModelStore;
use crate::sound::Sound;

/// Fils de calcul : au-delà, le gain est faible et le PC s'en ressent.
const THREADS: i32 = 4;

/// Modèle chargé en mémoire.
pub struct Recognizer(OfflineRecognizer);

impl Recognizer {
    /// Vérifie l'empreinte des modèles de `store`, puis les charge. Bloquant, quelques secondes.
    ///
    /// # Errors
    ///
    /// [`VoiceError::ModelsMissing`] si un fichier manque ou a changé, [`VoiceError::Recognition`]
    /// si le modèle ne se charge pas.
    pub fn load(store: &ModelStore) -> Result<Self, VoiceError> {
        // Le modèle est lu par une bibliothèque C++ : un fichier abîmé ne doit pas l'atteindre.
        store.verify()?;
        let folder = store.folder();
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: Some(path(folder, "encoder.int8.onnx")?),
            decoder: Some(path(folder, "decoder.int8.onnx")?),
            joiner: Some(path(folder, "joiner.int8.onnx")?),
        };
        config.model_config.tokens = Some(path(folder, "tokens.txt")?);
        config.model_config.model_type = Some("nemo_transducer".to_owned());
        config.model_config.num_threads = THREADS;
        config.model_config.debug = false;
        OfflineRecognizer::create(&config)
            .map(Self)
            .ok_or(VoiceError::Recognition)
    }

    /// Texte dit dans `sound` ; vide si personne n'a parlé.
    ///
    /// # Errors
    ///
    /// [`VoiceError::Recognition`] si le modèle ne rend aucun résultat.
    pub fn transcribe(&self, sound: &Sound) -> Result<String, VoiceError> {
        if sound.is_empty() {
            return Ok(String::new());
        }
        let rate = i32::try_from(sound.sample_rate()).map_err(|_| VoiceError::Recognition)?;
        let stream = self.0.create_stream();
        stream.accept_waveform(rate, sound.samples());
        self.0.decode(&stream);
        let result = stream.get_result().ok_or(VoiceError::Recognition)?;
        Ok(result.text.trim().to_owned())
    }
}

fn path(folder: &Path, file: &str) -> Result<String, VoiceError> {
    let path = folder.join(file).into_os_string();
    path.into_string().map_err(|_| VoiceError::Recognition)
}
