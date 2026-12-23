//! Micro et modèles du PC (ADR-0020) : relie `nexus-voice` à la session.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nexus_session::{CancellationToken, Listening, VoiceEngine, VoiceError};
use nexus_voice::{Microphone, ModelStore, Recognizer};

/// Dossier des modèles, sous les données locales : ils ne suivent pas un compte itinérant.
const MODELS_FOLDER: &str = "voice-models";

/// Moteur de la voix, partagé avec les commandes et le raccourci.
pub type SharedVoice = Arc<LocalVoice>;

/// Voix du PC. Le modèle reste en mémoire tant qu'un profil peut parler.
pub struct LocalVoice {
    models: ModelStore,
    /// Un seul chargement à la fois.
    loading: Mutex<()>,
    loaded: Mutex<Loaded>,
    /// Une seule écriture à la fois, même si des écoutes annulées s'enchaînent.
    writing: Mutex<()>,
}

/// Modèle en mémoire. `generation` change à chaque libération.
#[derive(Default)]
struct Loaded {
    generation: u64,
    recognizer: Option<Arc<Recognizer>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LocalVoice {
    /// Moteur dont les modèles sont rangés sous `local_data`.
    pub fn shared(local_data: &Path) -> SharedVoice {
        Arc::new(Self {
            models: ModelStore::listening(&local_data.join(MODELS_FOLDER)),
            loading: Mutex::default(),
            loaded: Mutex::default(),
            writing: Mutex::default(),
        })
    }

    /// Libère la mémoire du modèle, sans attendre un chargement en cours : son résultat ne sera
    /// pas gardé.
    pub fn unload(&self) {
        let mut loaded = locked(&self.loaded);
        loaded.generation += 1;
        loaded.recognizer = None;
    }

    fn generation(&self) -> u64 {
        locked(&self.loaded).generation
    }

    /// Modèle chargé, au besoin maintenant ; un second appel attend le premier. Il n'est gardé que
    /// si rien ne l'a libéré depuis `generation`, début de l'écoute.
    fn recognizer(&self, generation: u64) -> Result<Arc<Recognizer>, VoiceError> {
        let _loading = locked(&self.loading);
        if let Some(recognizer) = &locked(&self.loaded).recognizer {
            return Ok(Arc::clone(recognizer));
        }
        let recognizer = Arc::new(Recognizer::load(&self.models).map_err(translated)?);
        let mut loaded = locked(&self.loaded);
        if loaded.generation == generation {
            loaded.recognizer = Some(Arc::clone(&recognizer));
            tracing::info!("modèle de voix chargé");
        }
        Ok(recognizer)
    }
}

/// Moteur confié à la session.
pub struct Engine(pub SharedVoice);

impl VoiceEngine for Engine {
    fn is_installed(&self) -> bool {
        self.0.models.is_installed()
    }

    fn total_bytes(&self) -> u64 {
        self.0.models.total_bytes()
    }

    fn install(
        &self,
        progress: &(dyn Fn(u64) + Send + Sync),
        cancel: &CancellationToken,
    ) -> Result<(), VoiceError> {
        // Appelé sur un fil dédié : attendre ici ne bloque ni la fenêtre ni les autres commandes.
        tauri::async_runtime::block_on(self.0.models.install(progress, cancel)).map_err(translated)
    }

    fn listen(&self) -> Result<Box<dyn Listening>, VoiceError> {
        let generation = self.0.generation();
        let microphone = Microphone::open().map_err(translated)?;
        // Le modèle se charge pendant que l'utilisateur parle.
        let voice = Arc::clone(&self.0);
        std::thread::spawn(move || {
            if let Err(error) = voice.recognizer(generation) {
                tracing::warn!(%error, "modèle de voix non chargé d'avance");
            }
        });
        Ok(Box::new(OpenMicrophone {
            microphone,
            voice: Arc::clone(&self.0),
            generation,
        }))
    }
}

struct OpenMicrophone {
    microphone: Microphone,
    voice: SharedVoice,
    generation: u64,
}

impl Listening for OpenMicrophone {
    fn finish(self: Box<Self>) -> Result<String, VoiceError> {
        let sound = self.microphone.close();
        if sound.is_empty() {
            return Ok(String::new());
        }
        let recognizer = self.voice.recognizer(self.generation)?;
        let _writing = locked(&self.voice.writing);
        recognizer.transcribe(&sound).map_err(translated)
    }
}

const fn translated(error: nexus_voice::VoiceError) -> VoiceError {
    match error {
        nexus_voice::VoiceError::Microphone => VoiceError::Microphone,
        nexus_voice::VoiceError::MicrophoneDenied => VoiceError::MicrophoneDenied,
        nexus_voice::VoiceError::ModelsMissing => VoiceError::ModelsMissing,
        nexus_voice::VoiceError::Recognition => VoiceError::Recognition,
        nexus_voice::VoiceError::Download => VoiceError::Download,
        nexus_voice::VoiceError::Disk => VoiceError::Disk,
        nexus_voice::VoiceError::Cancelled => VoiceError::Cancelled,
    }
}
