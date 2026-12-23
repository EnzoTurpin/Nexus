//! Micro, haut-parleur, modèles et interface simulés pour les tests de la voix.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nexus_agent::CancellationToken;
use serde_json::Value;

use crate::speech::{Speaking, SpeechEnd};
use crate::voice::{Listening, VoiceEngine, VoiceError, VoiceSink};
use crate::waking::{WakeCall, WakeEnd, Waking};

/// Micro et modèles simulés.
pub(crate) struct FakeEngine {
    pub(crate) installed: AtomicBool,
    pub(crate) install: Result<(), VoiceError>,
    pub(crate) microphone: Result<(), VoiceError>,
    pub(crate) heard: Result<&'static str, VoiceError>,
    /// Micros ouverts en ce moment.
    pub(crate) open: Arc<AtomicUsize>,
    pub(crate) can_speak: bool,
    pub(crate) speech: Arc<FakeSpeech>,
    pub(crate) can_wake: bool,
    pub(crate) wake: Arc<FakeWake>,
}

/// Attentes ouvertes (`true` : juste après « Nexus »), et la fin de la dernière, que le test déclenche.
#[derive(Default)]
pub(crate) struct FakeWake {
    opened: Mutex<Vec<bool>>,
    end: Mutex<Option<WakeEnd>>,
}

impl FakeWake {
    pub(crate) fn opened(&self) -> Vec<bool> {
        self.opened.lock().expect("verrou libre").clone()
    }

    pub(crate) fn end(&self, result: Result<WakeCall, VoiceError>) {
        let end = self.end.lock().expect("verrou libre").take();
        end.expect("attente commencée")(result);
    }
}

struct FakeWaking(Arc<AtomicUsize>);

impl Waking for FakeWaking {}

impl Drop for FakeWaking {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Ce que NEXUS dit, et la fin de sa dernière lecture, que le test déclenche.
#[derive(Default)]
pub(crate) struct FakeSpeech {
    said: Mutex<Vec<String>>,
    end: Mutex<Option<SpeechEnd>>,
}

impl FakeSpeech {
    /// Étapes des lectures : « voix 9 », les textes, « fini », puis « tu » quand elle est abandonnée.
    pub(crate) fn said(&self) -> Vec<String> {
        self.said.lock().expect("verrou libre").clone()
    }

    fn note(&self, step: String) {
        self.said.lock().expect("verrou libre").push(step);
    }

    pub(crate) fn end(&self, result: Result<(), VoiceError>) {
        let end = self.end.lock().expect("verrou libre").take();
        end.expect("lecture commencée")(result);
    }
}

struct FakeSpeaking(Arc<FakeSpeech>);

impl Speaking for FakeSpeaking {
    fn say(&self, delta: &str) {
        self.0.note(delta.to_owned());
    }

    fn finish(&self) {
        self.0.note("fini".to_owned());
    }
}

impl Drop for FakeSpeaking {
    fn drop(&mut self) {
        self.0.note("tu".to_owned());
    }
}

struct FakeListening {
    heard: Result<&'static str, VoiceError>,
    open: Arc<AtomicUsize>,
}

impl Drop for FakeListening {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Listening for FakeListening {
    fn finish(self: Box<Self>) -> Result<String, VoiceError> {
        self.heard.map(str::to_owned)
    }
}

impl VoiceEngine for FakeEngine {
    fn is_installed(&self) -> bool {
        self.installed.load(Ordering::SeqCst)
    }

    fn can_speak(&self) -> bool {
        self.can_speak
    }

    fn can_wake(&self) -> bool {
        self.can_wake
    }

    fn missing_bytes(&self) -> u64 {
        if self.is_installed() { 0 } else { 100 }
    }

    fn total_bytes(&self) -> u64 {
        100
    }

    fn install(
        &self,
        progress: &(dyn Fn(u64) + Send + Sync),
        _cancel: &CancellationToken,
    ) -> Result<(), VoiceError> {
        progress(40);
        self.installed.store(self.install.is_ok(), Ordering::SeqCst);
        self.install
    }

    fn listen(&self) -> Result<Box<dyn Listening>, VoiceError> {
        self.microphone?;
        self.open.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeListening {
            heard: self.heard,
            open: Arc::clone(&self.open),
        }))
    }

    fn wake(&self, attentive: bool, ended: WakeEnd) -> Result<Box<dyn Waking>, VoiceError> {
        self.microphone?;
        self.open.fetch_add(1, Ordering::SeqCst);
        self.wake
            .opened
            .lock()
            .expect("verrou libre")
            .push(attentive);
        *self.wake.end.lock().expect("verrou libre") = Some(ended);
        Ok(Box::new(FakeWaking(Arc::clone(&self.open))))
    }

    fn speak(&self, voice: u8, ended: SpeechEnd) -> Box<dyn Speaking> {
        self.speech.note(format!("voix {voice}"));
        *self.speech.end.lock().expect("verrou libre") = Some(ended);
        Box::new(FakeSpeaking(Arc::clone(&self.speech)))
    }
}

pub(crate) fn engine() -> FakeEngine {
    FakeEngine {
        installed: AtomicBool::new(true),
        install: Ok(()),
        microphone: Ok(()),
        heard: Ok("quelle heure est-il ?"),
        open: Arc::default(),
        can_speak: true,
        speech: Arc::default(),
        can_wake: true,
        wake: Arc::default(),
    }
}

pub(crate) fn recording() -> (VoiceSink, Arc<Mutex<Vec<Value>>>) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&received);
    let sink: VoiceSink = Arc::new(move |event| {
        let json = serde_json::to_value(event).expect("événement sérialisé");
        kept.lock().expect("verrou libre").push(json);
    });
    (sink, received)
}

pub(crate) fn seen(received: &Mutex<Vec<Value>>) -> Vec<Value> {
    received.lock().expect("verrou libre").clone()
}
