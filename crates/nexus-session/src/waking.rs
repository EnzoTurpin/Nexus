//! Appel « Nexus » (ADR-0020, D13) : micro ouvert en continu, en attente du nom de NEXUS.
//!
//! [`AppCore::tend_waking`], appelée plusieurs fois par seconde, ouvre le micro quand tout le permet et
//! le ferme sinon. Un verrouillage, l'arrêt d'urgence, une écoute au bouton et une lecture le ferment
//! sans attendre ce passage.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nexus_agent::SecretString;

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::ipc::{IpcError, VoiceEventDto, WakeStateDto};
use crate::voice::{VoiceEngine, VoiceError, VoiceSink};

/// Ce que l'attente a donné.
#[derive(Clone, PartialEq, Eq)]
pub enum WakeCall {
    /// « Nexus » seul : la demande va suivre.
    Name,
    /// Une demande, à envoyer comme un message dicté.
    Request(String),
    /// Personne n'a parlé après « Nexus ».
    Silence,
}

/// Appelé une seule fois à la fin de l'attente, depuis un autre fil ; jamais si elle a été
/// abandonnée.
pub type WakeEnd = Box<dyn FnOnce(Result<WakeCall, VoiceError>) + Send>;

/// Micro en attente d'un appel. L'abandonner le ferme sur-le-champ.
pub trait Waking: Send {}

/// Après une demande, temps laissé à son message pour partir : le micro ne se rouvre pas entre-temps.
const REQUEST_SENT: Duration = Duration::from_secs(2);

/// Après « Nexus », temps laissé à la réponse parlée pour commencer.
const ANSWER_STARTED: Duration = Duration::from_millis(500);

/// Au-delà, « Nexus » est oublié : un micro rouvert plus tard n'accepte pas n'importe quelle phrase.
const CALL_REMEMBERED: Duration = Duration::from_secs(15);

/// Attente avant de regarder à nouveau si le détecteur est téléchargé.
const MODELS_CHECKED: Duration = Duration::from_secs(2);

/// Attente avant de réessayer un micro en échec.
const RETRY: Duration = Duration::from_secs(30);

/// Attente du profil ouvert, fermée avec sa session.
#[derive(Default)]
pub(crate) struct WakeDesk {
    desk: Mutex<Desk>,
}

#[derive(Default)]
struct Desk {
    enabled: bool,
    paused: bool,
    closed: bool,
    sink: Option<VoiceSink>,
    phase: Phase,
    last_id: u64,
    /// Nombre de fermetures : une ouverture décidée avant la dernière n'a pas lieu.
    cancels: u64,
    /// Instant où « Nexus » a été dit seul : l'attente qui suit accepte toute phrase.
    called_at: Option<Instant>,
    /// Pas d'ouverture avant cet instant.
    not_before: Option<Instant>,
    /// L'échec du micro a été dit : il n'est pas répété à chaque essai.
    failed: bool,
    /// Dernier état montré.
    shown: WakeStateDto,
}

#[derive(Default)]
enum Phase {
    #[default]
    Closed,
    Opening(u64),
    Open(
        u64,
        #[expect(dead_code, reason = "gardé pour son abandon, qui ferme le micro")] Box<dyn Waking>,
    ),
}

impl Phase {
    const fn id(&self) -> Option<u64> {
        match self {
            Self::Closed => None,
            Self::Opening(id) | Self::Open(id, _) => Some(*id),
        }
    }
}

impl Desk {
    fn emit(&self, event: VoiceEventDto) {
        if let Some(sink) = &self.sink {
            sink(event);
        }
    }

    fn show(&mut self, state: WakeStateDto) {
        if self.shown != state {
            self.shown = state;
            self.emit(VoiceEventDto::Waking { state });
        }
    }

    /// Ferme le micro et le rend, à abandonner hors du verrou.
    fn shut(&mut self) -> Phase {
        let previous = std::mem::take(&mut self.phase);
        self.show(if self.enabled && self.paused {
            WakeStateDto::Paused
        } else {
            WakeStateDto::Off
        });
        previous
    }
}

impl WakeDesk {
    pub(crate) fn is_enabled(&self) -> Result<bool, SessionError> {
        Ok(lock(&self.desk)?.enabled)
    }

    fn change(&self, change: impl FnOnce(&mut Desk)) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        change(&mut desk);
        desk.cancels += 1;
        let microphone = desk.shut();
        drop(desk);
        drop(microphone);
        Ok(())
    }

    /// Active l'appel, ou le coupe avec l'attente en cours.
    pub(crate) fn set_enabled(&self, enabled: bool) -> Result<(), SessionError> {
        self.change(|desk| {
            desk.enabled = enabled;
            desk.paused = false;
            desk.called_at = None;
            desk.not_before = None;
            desk.failed = false;
        })
    }

    /// Suspend l'attente jusqu'à ce que l'utilisateur la reprenne, ou la reprend.
    fn pause(&self, paused: bool) -> Result<(), SessionError> {
        self.change(|desk| {
            desk.paused = paused;
            desk.called_at = None;
            desk.not_before = None;
        })
    }

    /// Branche l'interface, qui montre que le micro est ouvert et envoie la demande.
    pub(crate) fn watch(&self, sink: VoiceSink) -> Result<(), SessionError> {
        self.unwatch()?;
        let mut desk = lock(&self.desk)?;
        let state = desk.shown;
        desk.sink = Some(sink);
        if state != WakeStateDto::Off {
            desk.emit(VoiceEventDto::Waking { state });
        }
        Ok(())
    }

    /// Oublie l'interface, dont la page disparaît, et ferme le micro.
    pub(crate) fn unwatch(&self) -> Result<(), SessionError> {
        self.change(|desk| {
            desk.sink = None;
            desk.called_at = None;
        })
    }

    /// Ferme le micro jusqu'au prochain passage où il sera permis. « Nexus » reste entendu : c'est
    /// peut-être sa réponse qui commence.
    pub(crate) fn shut(&self) -> Result<(), SessionError> {
        self.change(|_| {})
    }

    /// Ferme le micro et oublie « Nexus » : l'utilisateur fait autre chose, et la prochaine phrase
    /// devra porter le nom.
    pub(crate) fn forget(&self) -> Result<(), SessionError> {
        self.change(|desk| desk.called_at = None)
    }

    /// À lire avant de décider d'ouvrir le micro, pour [`Self::begin`].
    fn cancels(&self) -> Result<u64, SessionError> {
        Ok(lock(&self.desk)?.cancels)
    }

    /// Ferme l'attente avec la session.
    pub(crate) fn close(&self) -> Result<(), SessionError> {
        lock(&self.desk)?.closed = true;
        self.unwatch()
    }

    /// État montré ; rien si le profil n'a pas activé l'appel.
    fn state(&self) -> Result<Option<WakeStateDto>, SessionError> {
        let desk = lock(&self.desk)?;
        Ok((desk.enabled && !desk.closed).then_some(desk.shown))
    }

    /// Réserve une ouverture du micro : son numéro, et s'il faut accepter toute phrase. Rien si le
    /// micro a été fermé depuis `cancels`.
    fn begin(&self, cancels: u64) -> Result<Option<(u64, bool)>, SessionError> {
        let mut desk = lock(&self.desk)?;
        let allowed = desk.enabled && !desk.paused && !desk.closed && desk.sink.is_some();
        let early = desk.not_before.is_some_and(|start| Instant::now() < start);
        if desk.cancels != cancels || !allowed || early || desk.phase.id().is_some() {
            return Ok(None);
        }
        desk.last_id += 1;
        let id = desk.last_id;
        desk.phase = Phase::Opening(id);
        let called = desk.called_at.take();
        let attentive = called.is_some_and(|at| at.elapsed() < CALL_REMEMBERED);
        Ok(Some((id, attentive)))
    }

    /// Le micro de l'attente `id` est ouvert ; il se referme si elle a été arrêtée entre-temps.
    fn opened(
        &self,
        id: u64,
        attentive: bool,
        waking: Box<dyn Waking>,
    ) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.phase.id() != Some(id) {
            drop(desk);
            drop(waking);
            return Ok(());
        }
        desk.phase = Phase::Open(id, waking);
        desk.show(if attentive {
            WakeStateDto::Attentive
        } else {
            WakeStateDto::Listening
        });
        Ok(())
    }

    /// Abandonne l'attente `id` sans rien dire : le détecteur n'est pas encore téléchargé.
    fn postpone(&self, id: u64) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.phase.id() == Some(id) {
            desk.phase = Phase::Closed;
            desk.not_before = Some(Instant::now() + MODELS_CHECKED);
        }
        Ok(())
    }

    /// Termine l'attente `id`, et dit si « Nexus » vient d'être appelé. Sans effet si elle a été
    /// arrêtée entre-temps : son texte est oublié.
    fn ended(&self, id: u64, result: Result<WakeCall, VoiceError>) -> Result<bool, SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.phase.id() != Some(id) {
            return Ok(false);
        }
        let microphone = desk.shut();
        let named = matches!(result, Ok(WakeCall::Name));
        // Une attente menée au bout prouve que le micro marche : l'ouvrir ne suffit pas.
        desk.failed &= result.is_err();
        match result {
            Ok(WakeCall::Name) => {
                let now = Instant::now();
                desk.called_at = Some(now);
                desk.not_before = Some(now + ANSWER_STARTED);
            }
            Ok(WakeCall::Request(text)) => {
                desk.not_before = Some(Instant::now() + REQUEST_SENT);
                desk.emit(VoiceEventDto::Heard {
                    text,
                    cut_short: false,
                });
            }
            Ok(WakeCall::Silence) => {}
            Err(error) => desk.fail(error),
        }
        drop(desk);
        drop(microphone);
        Ok(named)
    }
}

impl Desk {
    /// Réessaiera plus tard ; l'échec n'est dit qu'une fois.
    fn fail(&mut self, error: VoiceError) {
        self.not_before = Some(Instant::now() + RETRY);
        if !std::mem::replace(&mut self.failed, true) {
            let code = IpcError::from(SessionError::Voice(error)).code;
            self.emit(VoiceEventDto::Failed { code });
        }
    }
}

impl AppCore {
    /// Active ou coupe l'appel « Nexus » du profil ouvert, PIN redemandé : il laisse le micro ouvert.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé, [`SessionError::VoiceDisabled`] sans la voix, ou stockage en échec.
    pub async fn set_wake_enabled(
        &self,
        pin: Option<SecretString>,
        enabled: bool,
    ) -> Result<(), SessionError> {
        let session = self.active().await?;
        if enabled && !session.listening.is_enabled()? {
            return Err(SessionError::VoiceDisabled);
        }
        let unlocked = self.unlock_again(&session.profile, pin).await?;
        self.with_registry(move |registry| Ok(registry.set_wake_enabled(&unlocked, enabled)?))
            .await?;
        session.waking.set_enabled(enabled)?;
        tracing::info!(enabled, "appel par le nom réglé");
        Ok(())
    }

    /// Suspend l'attente de « Nexus » jusqu'à ce que l'utilisateur la reprenne, ou la reprend.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn pause_waking(&self, paused: bool) -> Result<(), SessionError> {
        match self.session.lock().await.clone() {
            Some(session) => session.waking.pause(paused),
            None => Ok(()),
        }
    }

    /// Ouvre ou ferme le micro de l'attente selon ce qui se passe, et rend son état ; rien sans
    /// profil ouvert ou si l'appel n'est pas activé. `away` : personne n'est devant le PC, Windows
    /// est verrouillé. `answer` est dit quand « Nexus » est appelé seul.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn tend_waking(
        &self,
        engine: Arc<dyn VoiceEngine>,
        away: bool,
        answer: &'static str,
    ) -> Result<Option<WakeStateDto>, SessionError> {
        let Some(session) = self.session.lock().await.clone() else {
            return Ok(None);
        };
        if session.waking.state()?.is_none() {
            return Ok(None);
        }
        let cancels = session.waking.cancels()?;
        if away || is_used(&session)? {
            session.waking.forget()?;
        } else if session.speech.is_speaking()? {
            session.waking.shut()?;
        } else if let Some((id, attentive)) = session.waking.begin(cancels)? {
            open(&session, engine, id, attentive, answer).await?;
        }
        session.waking.state()
    }
}

/// Vrai si la voix est coupée, ou si l'utilisateur se sert déjà de NEXUS : écoute au bouton, tour en
/// cours.
fn is_used(session: &Session) -> Result<bool, SessionError> {
    Ok(!session.listening.is_idle()? || session.is_answering()?)
}

async fn open(
    session: &Arc<Session>,
    engine: Arc<dyn VoiceEngine>,
    id: u64,
    attentive: bool,
    answer: &'static str,
) -> Result<(), SessionError> {
    let owner = Arc::downgrade(session);
    let speaker = Arc::clone(&engine);
    let ended: WakeEnd = Box::new(move |result| {
        let Some(session) = owner.upgrade() else {
            return;
        };
        if let Err(error) = finish(&session, speaker.as_ref(), id, result, answer) {
            tracing::warn!(%error, "fin de l'attente non enregistrée");
        }
    });
    let opened = blocking(move || {
        if !engine.can_wake() {
            return Ok(None);
        }
        Ok(Some(engine.wake(attentive, ended)?))
    })
    .await;
    match opened {
        Ok(Some(waking)) => session.waking.opened(id, attentive, waking),
        Ok(None) => session.waking.postpone(id),
        Err(SessionError::Voice(error)) => session.waking.ended(id, Err(error)).map(|_| ()),
        Err(error) => Err(error),
    }
}

/// Appelé depuis le fil d'écoute, qui peut attendre.
fn finish(
    session: &Session,
    engine: &dyn VoiceEngine,
    id: u64,
    result: Result<WakeCall, VoiceError>,
    answer: &str,
) -> Result<(), SessionError> {
    let cancels = session.speech.cancels()?;
    if !session.waking.ended(id, result)? {
        return Ok(());
    }
    tracing::info!("NEXUS appelé par son nom, demande attendue");
    let settings = session.speech.settings()?;
    if settings.enabled && engine.can_speak() {
        session
            .speech
            .say(engine, settings.voice, cancels, answer)?;
    }
    Ok(())
}
