//! Voix de NEXUS par Supertonic 3, sur le processeur.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsSupertonicModelConfig,
};

use crate::error::VoiceError;
use crate::models::ModelStore;
use crate::sound::Sound;

/// Fils de calcul : au-delà, le gain est faible et le PC s'en ressent.
const THREADS: i32 = 4;

/// Étapes de calcul : davantage n'améliore plus guère la voix, et la ralentit.
const STEPS: i32 = 8;

/// Débit, 1 étant celui du modèle, trop lent. À 1,25 la voix par défaut dit environ 230 mots par
/// minute ; au-delà, Parakeet commence à mal reconnaître ce qu'elle dit.
const SPEED: f32 = 1.25;

/// Modèle de la parole chargé en mémoire.
pub struct Synthesizer {
    model: OfflineTts,
    /// Une phrase à la fois : une lecture coupée finit la sienne avant que la suivante ne calcule.
    speaking: Mutex<()>,
}

impl Synthesizer {
    /// Vérifie l'empreinte des modèles de `store`, puis les charge. Bloquant.
    ///
    /// # Errors
    ///
    /// [`VoiceError::ModelsMissing`] si un fichier manque ou a changé, [`VoiceError::Synthesis`]
    /// si le modèle ne se charge pas.
    pub fn load(store: &ModelStore) -> Result<Self, VoiceError> {
        // Le modèle est lu par une bibliothèque C++ : un fichier abîmé ne doit pas l'atteindre.
        store.verify()?;
        let path = |file: &str| {
            let path = store.folder().join(file).into_os_string();
            path.into_string()
                .map(Some)
                .map_err(|_| VoiceError::Synthesis)
        };
        let mut config = OfflineTtsConfig::default();
        config.model.supertonic = OfflineTtsSupertonicModelConfig {
            duration_predictor: path("duration_predictor.int8.onnx")?,
            text_encoder: path("text_encoder.int8.onnx")?,
            vector_estimator: path("vector_estimator.int8.onnx")?,
            vocoder: path("vocoder.int8.onnx")?,
            tts_json: path("tts.json")?,
            unicode_indexer: path("unicode_indexer.bin")?,
            voice_style: path("voice.bin")?,
        };
        config.model.num_threads = THREADS;
        config.model.debug = false;
        OfflineTts::create(&config)
            .map(|model| Self {
                model,
                speaking: Mutex::default(),
            })
            .ok_or(VoiceError::Synthesis)
    }

    /// Dit `text`, déjà écrit comme il se prononce, avec la voix `voice`. S'arrête tôt et rend un
    /// son incomplet dès que `silence` est vrai.
    ///
    /// # Errors
    ///
    /// [`VoiceError::Synthesis`] si le modèle ne rend aucun son.
    pub fn say(
        &self,
        text: &str,
        voice: u8,
        silence: &Arc<AtomicBool>,
    ) -> Result<Sound, VoiceError> {
        // La bibliothèque interrompt le programme sur un caractère nul.
        if text.contains('\0') {
            return Err(VoiceError::Synthesis);
        }
        let _speaking = self.speaking.lock().unwrap_or_else(PoisonError::into_inner);
        let config = GenerationConfig {
            sid: i32::from(voice),
            num_steps: STEPS,
            speed: SPEED,
            extra: Some(HashMap::from([("lang".to_owned(), "fr".into())])),
            ..GenerationConfig::default()
        };
        let silence = Arc::clone(silence);
        let goes_on = move |_: &[f32], _: f32| !silence.load(Ordering::Acquire);
        let audio = self
            .model
            .generate_with_config(text, &config, Some(goes_on))
            .ok_or(VoiceError::Synthesis)?;
        let rate = u32::try_from(audio.sample_rate()).map_err(|_| VoiceError::Synthesis)?;
        let mut sound = Sound::new(rate);
        sound.push(audio.samples().iter().copied(), 1);
        Ok(sound)
    }
}
