//! Lecture des réponses à voix haute (ADR-0020) : une seule à la fois, que l'utilisateur, une
//! écoute, un verrouillage ou l'arrêt d'urgence font taire sur-le-champ.
//!
//! NEXUS ne lit que la réponse à un message dicté. Un accord se donne toujours à l'écran : sa
//! demande n'est pas lue.

use std::sync::{Arc, Mutex};

use nexus_storage::{SPEECH_VOICES, SpeechSettings};

use crate::broker::EventSink;
use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::ipc::{IpcError, TurnEventDto, TurnOutcomeDto, VoiceEventDto};
use crate::voice::{VoiceEngine, VoiceError, VoiceSink};

/// Appelé à la fin d'une lecture, depuis un autre fil ; jamais si elle a été abandonnée.
pub type SpeechEnd = Box<dyn FnOnce(Result<(), VoiceError>) + Send>;

/// Lecture en cours. L'abandonner la fait taire sur-le-champ, sans bloquer.
pub trait Speaking: Send {
    /// Ajoute la suite de la réponse.
    fn say(&self, delta: &str);

    /// La réponse est complète : la lecture va à son terme.
    fn finish(&self);
}

/// Lecture du profil ouvert, fermée avec sa session.
pub(crate) struct SpeechDesk {
    desk: Mutex<Desk>,
}

struct Desk {
    settings: SpeechSettings,
    closed: bool,
    sink: Option<VoiceSink>,
    current: Option<(u64, Box<dyn Speaking>)>,
    last_id: u64,
    /// Nombre de demandes de silence : une lecture demandée avant la dernière ne commence plus.
    cancels: u64,
}

impl Desk {
    fn emit(&self, event: VoiceEventDto) {
        if let Some(sink) = &self.sink {
            sink(event);
        }
    }

    /// Fait taire la lecture en cours, et celle qui se prépare.
    fn cancel(&mut self) {
        self.cancels += 1;
        self.silence();
    }

    fn silence(&mut self) {
        if self.current.take().is_some() {
            self.emit(VoiceEventDto::Speaking { active: false });
        }
    }
}

impl SpeechDesk {
    pub(crate) fn new(settings: SpeechSettings) -> Arc<Self> {
        Arc::new(Self {
            desk: Mutex::new(Desk {
                settings,
                closed: false,
                sink: None,
                current: None,
                last_id: 0,
                cancels: 0,
            }),
        })
    }

    pub(crate) fn settings(&self) -> Result<SpeechSettings, SessionError> {
        Ok(lock(&self.desk)?.settings)
    }

    /// Change les réglages ; couper la lecture fait taire celle en cours.
    fn configure(&self, settings: SpeechSettings) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        desk.settings = settings;
        if !settings.enabled {
            desk.cancel();
        }
        Ok(())
    }

    /// Branche l'interface, qui montre le bouton pour faire taire NEXUS.
    pub(crate) fn watch(&self, sink: VoiceSink) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        desk.silence();
        desk.sink = Some(sink);
        Ok(())
    }

    /// Oublie l'interface, dont la page disparaît, et fait taire NEXUS.
    pub(crate) fn unwatch(&self) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        desk.cancel();
        desk.sink = None;
        Ok(())
    }

    pub(crate) fn is_speaking(&self) -> Result<bool, SessionError> {
        Ok(lock(&self.desk)?.current.is_some())
    }

    /// Dit `text` en entier avec la voix `voice`, sauf si le silence a été demandé depuis
    /// `cancels`.
    pub(crate) fn say(
        self: &Arc<Self>,
        engine: &dyn VoiceEngine,
        voice: u8,
        cancels: u64,
        text: &str,
    ) -> Result<(), SessionError> {
        if let Some(id) = self.begin(engine, voice, cancels)? {
            self.with(id, |speaking| {
                speaking.say(text);
                speaking.finish();
            })?;
        }
        Ok(())
    }

    /// Nombre de demandes de silence, à lire avant de préparer une lecture.
    pub(crate) fn cancels(&self) -> Result<u64, SessionError> {
        Ok(lock(&self.desk)?.cancels)
    }

    /// Commence une lecture à la place de la précédente, et rend son numéro ; rien si la session
    /// est fermée, si aucune interface ne peut la faire taire, ou si le silence a été demandé depuis
    /// `cancels`.
    pub(crate) fn begin(
        self: &Arc<Self>,
        engine: &dyn VoiceEngine,
        voice: u8,
        cancels: u64,
    ) -> Result<Option<u64>, SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.cancels != cancels {
            return Ok(None);
        }
        desk.silence();
        if desk.closed || desk.sink.is_none() {
            return Ok(None);
        }
        desk.last_id += 1;
        let id = desk.last_id;
        let owner = Arc::downgrade(self);
        let ended: SpeechEnd = Box::new(move |result| {
            let Some(owner) = owner.upgrade() else {
                return;
            };
            if let Err(error) = owner.ended(id, result) {
                tracing::warn!(%error, "fin de la lecture non enregistrée");
            }
        });
        desk.current = Some((id, engine.speak(voice, ended)));
        desk.emit(VoiceEventDto::Speaking { active: true });
        Ok(Some(id))
    }

    fn ended(&self, id: u64, result: Result<(), VoiceError>) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.current.as_ref().is_none_or(|(now, _)| *now != id) {
            return Ok(());
        }
        desk.silence();
        if let Err(error) = result {
            let code = IpcError::from(SessionError::Voice(error)).code;
            desk.emit(VoiceEventDto::SpeechFailed { code });
        }
        Ok(())
    }

    /// Agit sur la lecture `id`, sans effet si elle s'est tue.
    fn with(&self, id: u64, action: impl FnOnce(&dyn Speaking)) -> Result<(), SessionError> {
        if let Some((now, speaking)) = &lock(&self.desk)?.current
            && *now == id
        {
            action(speaking.as_ref());
        }
        Ok(())
    }

    /// Fait taire la lecture `id`, et elle seule.
    fn abandon(&self, id: u64) -> Result<(), SessionError> {
        self.ended(id, Ok(()))
    }

    /// Fait taire la lecture en cours, et celle qui se prépare.
    pub(crate) fn silence(&self) -> Result<(), SessionError> {
        lock(&self.desk)?.cancel();
        Ok(())
    }

    /// Ferme la lecture avec la session.
    pub(crate) fn close(&self) -> Result<(), SessionError> {
        lock(&self.desk)?.closed = true;
        self.unwatch()
    }
}

impl AppCore {
    /// Choisit la voix du profil ouvert, et si NEXUS lit ses réponses. Le PIN n'est pas redemandé :
    /// ces réglages n'ouvrent pas le micro et ne donnent aucun droit.
    ///
    /// # Errors
    ///
    /// [`SessionError::UnknownVoice`], pas de profil ouvert, ou stockage en échec.
    pub async fn set_speech(&self, enabled: bool, voice: u8) -> Result<(), SessionError> {
        check(voice)?;
        let session = self.active().await?;
        let settings = SpeechSettings { enabled, voice };
        let id = session.profile.clone();
        self.with_registry(move |registry| Ok(registry.set_speech_settings(&id, settings)?))
            .await?;
        session.speech.configure(settings)?;
        tracing::info!(enabled, voice, "lecture réglée");
        Ok(())
    }

    /// Dit `sample` avec la voix `voice`, pour la choisir.
    ///
    /// # Errors
    ///
    /// Voix inconnue, coupée ou pas encore téléchargée.
    pub async fn preview_voice(
        &self,
        engine: Arc<dyn VoiceEngine>,
        voice: u8,
        sample: &str,
    ) -> Result<(), SessionError> {
        check(voice)?;
        let session = self.active().await?;
        let cancels = session.speech.cancels()?;
        if !session.listening.is_enabled()? {
            return Err(SessionError::VoiceDisabled);
        }
        if !can_speak(&engine).await? {
            return Err(SessionError::VoiceNotInstalled);
        }
        if let Some(id) = begin(&session, engine.as_ref(), voice, cancels)? {
            session.speech.with(id, |speaking| {
                speaking.say(sample);
                speaking.finish();
            })?;
        }
        Ok(())
    }

    /// Fait taire NEXUS.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn stop_speaking(&self) -> Result<(), SessionError> {
        match self.session.lock().await.clone() {
            Some(session) => session.speech.silence(),
            None => Ok(()),
        }
    }

    /// Envoie un message dicté, comme [`AppCore::send_message`], et lit la réponse à mesure qu'elle
    /// s'écrit si le profil le veut.
    ///
    /// # Errors
    ///
    /// Celles de [`AppCore::send_message`]. Une lecture impossible n'empêche pas la réponse.
    pub async fn send_dictated_message(
        &self,
        text: &str,
        engine: Arc<dyn VoiceEngine>,
        sink: EventSink,
    ) -> Result<TurnOutcomeDto, SessionError> {
        let session = self.active().await?;
        // Un nouveau message rend la lecture précédente inutile.
        session.speech.silence()?;
        let id = match begin_answer(&session, engine).await {
            Ok(id) => id,
            Err(error) => {
                tracing::warn!(%error, "réponse non lue");
                None
            }
        };
        let Some(id) = id else {
            return self.run_message(&session, text, sink).await;
        };
        let desk = Arc::clone(&session.speech);
        let relayed: EventSink = Arc::new(move |event| {
            if let Err(error) = read_event(&desk, id, &event) {
                tracing::warn!(%error, "réponse non lue");
            }
            sink(event);
        });
        let outcome = self.run_message(&session, text, relayed).await;
        if matches!(outcome, Ok(TurnOutcomeDto::Cancelled) | Err(_)) {
            // Seulement la sienne : un aperçu a pu commencer depuis.
            session.speech.abandon(id)?;
        } else {
            session.speech.with(id, |speaking| speaking.finish())?;
        }
        outcome
    }
}

const fn check(voice: u8) -> Result<(), SessionError> {
    if voice < SPEECH_VOICES {
        Ok(())
    } else {
        Err(SessionError::UnknownVoice)
    }
}

async fn can_speak(engine: &Arc<dyn VoiceEngine>) -> Result<bool, SessionError> {
    let engine = Arc::clone(engine);
    blocking(move || Ok(engine.can_speak())).await
}

/// Commence la lecture d'une réponse ; rien si le profil ne la veut pas ou ne peut pas l'avoir.
async fn begin_answer(
    session: &Session,
    engine: Arc<dyn VoiceEngine>,
) -> Result<Option<u64>, SessionError> {
    let cancels = session.speech.cancels()?;
    let settings = session.speech.settings()?;
    if !settings.enabled || !session.listening.is_enabled()? || !can_speak(&engine).await? {
        return Ok(None);
    }
    begin(session, engine.as_ref(), settings.voice, cancels)
}

/// Commence une lecture, sauf si le micro est ouvert ou si la voix vient d'être coupée. Vérifié une
/// fois la lecture commencée : une écoute qui s'ouvre au même instant la fait taire, ou est vue ici.
fn begin(
    session: &Session,
    engine: &dyn VoiceEngine,
    voice: u8,
    cancels: u64,
) -> Result<Option<u64>, SessionError> {
    let Some(id) = session.speech.begin(engine, voice, cancels)? else {
        return Ok(None);
    };
    // NEXUS ne s'entend pas lui-même.
    session.waking.shut()?;
    if session.listening.allows_speech()? {
        return Ok(Some(id));
    }
    session.speech.abandon(id)?;
    Ok(None)
}

fn read_event(desk: &SpeechDesk, id: u64, event: &TurnEventDto) -> Result<(), SessionError> {
    match event {
        TurnEventDto::TextDelta { text } => desk.with(id, |speaking| speaking.say(text)),
        // Ce qui précède un outil forme une phrase finie, même sans point.
        TurnEventDto::ToolCall { .. } => desk.with(id, |speaking| speaking.say("\n")),
        _ => Ok(()),
    }
}
