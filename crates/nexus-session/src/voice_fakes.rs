//! Micro, modèles et interface simulés pour les tests de la voix.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nexus_agent::CancellationToken;
use serde_json::Value;

use crate::voice::{Listening, VoiceEngine, VoiceError, VoiceSink};

/// Micro et modèles simulés.
pub(crate) struct FakeEngine {
    pub(crate) installed: AtomicBool,
    pub(crate) install: Result<(), VoiceError>,
    pub(crate) microphone: Result<(), VoiceError>,
    pub(crate) heard: Result<&'static str, VoiceError>,
    /// Micros ouverts en ce moment.
    pub(crate) open: Arc<AtomicUsize>,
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
}

pub(crate) fn engine() -> FakeEngine {
    FakeEngine {
        installed: AtomicBool::new(true),
        install: Ok(()),
        microphone: Ok(()),
        heard: Ok("quelle heure est-il ?"),
        open: Arc::default(),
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
