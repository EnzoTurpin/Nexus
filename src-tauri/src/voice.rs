//! Micro, haut-parleur et modèles du PC (ADR-0020) : relie `nexus-voice` à la session.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nexus_session::{CancellationToken, Listening, Speaking, SpeechEnd, VoiceEngine, VoiceError};
use nexus_voice::{Microphone, ModelStore, Reader, Recognizer, Synthesizer};

/// Dossier des modèles, sous les données locales : ils ne suivent pas un compte itinérant.
const MODELS_FOLDER: &str = "voice-models";

/// Moteur de la voix, partagé avec les commandes et le raccourci.
pub type SharedVoice = Arc<LocalVoice>;

/// Voix du PC. Les modèles restent en mémoire tant qu'un profil peut parler.
pub struct LocalVoice {
    listening: ModelStore,
    speaking: ModelStore,
    recognizer: Slot<Recognizer>,
    synthesizer: Slot<Synthesizer>,
    /// Une seule écriture à la fois, même si des écoutes annulées s'enchaînent.
    writing: Mutex<()>,
}

/// Modèle gardé en mémoire.
struct Slot<T> {
    /// Un seul chargement à la fois.
    loading: Mutex<()>,
    loaded: Mutex<Loaded<T>>,
}

/// `generation` change à chaque libération.
struct Loaded<T> {
    generation: u64,
    model: Option<Arc<T>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T> Slot<T> {
    const fn empty() -> Self {
        Self {
            loading: Mutex::new(()),
            loaded: Mutex::new(Loaded {
                generation: 0,
                model: None,
            }),
        }
    }

    /// Libère la mémoire, sans attendre un chargement en cours : son résultat ne sera pas gardé.
    fn unload(&self) {
        let mut loaded = locked(&self.loaded);
        loaded.generation += 1;
        loaded.model = None;
    }

    fn generation(&self) -> u64 {
        locked(&self.loaded).generation
    }

    /// Modèle chargé, au besoin maintenant par `load` ; un second appel attend le premier. Il n'est
    /// gardé que si rien ne l'a libéré depuis `generation`.
    fn get(
        &self,
        generation: u64,
        load: impl FnOnce() -> Result<T, nexus_voice::VoiceError>,
    ) -> Result<Arc<T>, nexus_voice::VoiceError> {
        let _loading = locked(&self.loading);
        if let Some(model) = &locked(&self.loaded).model {
            return Ok(Arc::clone(model));
        }
        let model = Arc::new(load()?);
        let mut loaded = locked(&self.loaded);
        if loaded.generation == generation {
            loaded.model = Some(Arc::clone(&model));
            tracing::info!("modèle de voix chargé");
        }
        Ok(model)
    }
}

impl LocalVoice {
    /// Moteur dont les modèles sont rangés sous `local_data`.
    pub fn shared(local_data: &Path) -> SharedVoice {
        let root = local_data.join(MODELS_FOLDER);
        Arc::new(Self {
            listening: ModelStore::listening(&root),
            speaking: ModelStore::speaking(&root),
            recognizer: Slot::empty(),
            synthesizer: Slot::empty(),
            writing: Mutex::default(),
        })
    }

    /// Libère la mémoire des modèles.
    pub fn unload(&self) {
        self.recognizer.unload();
        self.synthesizer.unload();
    }

    fn recognizer(&self, generation: u64) -> Result<Arc<Recognizer>, VoiceError> {
        self.recognizer
            .get(generation, || Recognizer::load(&self.listening))
            .map_err(translated)
    }
}

/// Moteur confié à la session.
pub struct Engine(pub SharedVoice);

impl VoiceEngine for Engine {
    fn is_installed(&self) -> bool {
        self.0.listening.is_installed()
    }

    fn can_speak(&self) -> bool {
        self.0.speaking.is_installed()
    }

    fn missing_bytes(&self) -> u64 {
        self.0.listening.missing_bytes() + self.0.speaking.missing_bytes()
    }

    fn total_bytes(&self) -> u64 {
        self.0.listening.total_bytes() + self.0.speaking.total_bytes()
    }

    fn install(
        &self,
        progress: &(dyn Fn(u64) + Send + Sync),
        cancel: &CancellationToken,
    ) -> Result<(), VoiceError> {
        // Appelé sur un fil dédié : attendre ici ne bloque ni la fenêtre ni les autres commandes.
        let already = self.0.listening.total_bytes();
        tauri::async_runtime::block_on(async {
            self.0.listening.install(progress, cancel).await?;
            let progress = |received| progress(already + received);
            self.0.speaking.install(&progress, cancel).await
        })
        .map_err(translated)
    }

    fn listen(&self) -> Result<Box<dyn Listening>, VoiceError> {
        let generation = self.0.recognizer.generation();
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

    fn speak(&self, voice: u8, ended: SpeechEnd) -> Box<dyn Speaking> {
        let generation = self.0.synthesizer.generation();
        let engine = Arc::clone(&self.0);
        let load = move || {
            engine
                .synthesizer
                .get(generation, || Synthesizer::load(&engine.speaking))
        };
        let ended = move |result: Result<(), _>| ended(result.map_err(translated));
        Box::new(Reading(Reader::start(load, voice, ended)))
    }
}

struct Reading(Reader);

impl Speaking for Reading {
    fn say(&self, delta: &str) {
        self.0.say(delta);
    }

    fn finish(&self) {
        self.0.finish();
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
        nexus_voice::VoiceError::Loudspeaker => VoiceError::Loudspeaker,
        nexus_voice::VoiceError::Synthesis => VoiceError::Synthesis,
        nexus_voice::VoiceError::Download => VoiceError::Download,
        nexus_voice::VoiceError::Disk => VoiceError::Disk,
        nexus_voice::VoiceError::Cancelled => VoiceError::Cancelled,
    }
}
