//! Voix du profil ouvert (ADR-0020) : réglage protégé par le PIN, téléchargement des modèles et
//! écoute tant que l'utilisateur maintient le bouton ou le raccourci.
//!
//! La voix ne donne aucun droit : le texte entendu suit le chemin d'un message écrit, et un accord
//! se donne toujours à l'écran.

use std::sync::{Arc, Mutex};

use nexus_agent::{CancellationToken, SecretString};

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::ipc::{
    IpcError, SpeechStatusDto, VoiceEventDto, VoiceStatusDto, VoiceStopReason, WakeStatusDto,
};
use crate::speech::{Speaking, SpeechEnd};
use crate::waking::{WakeEnd, Waking};

/// Destinataire des étapes d'une écoute.
pub type VoiceSink = Arc<dyn Fn(VoiceEventDto) + Send + Sync>;

/// Échec du micro, des modèles ou de la reconnaissance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VoiceError {
    #[error("micro indisponible")]
    Microphone,
    #[error("micro refusé par Windows")]
    MicrophoneDenied,
    #[error("modèles de voix absents ou modifiés")]
    ModelsMissing,
    #[error("reconnaissance de la parole en échec")]
    Recognition,
    #[error("haut-parleur indisponible")]
    Loudspeaker,
    #[error("synthèse de la parole en échec")]
    Synthesis,
    #[error("téléchargement des modèles en échec")]
    Download,
    #[error("modèles impossibles à enregistrer")]
    Disk,
    #[error("téléchargement arrêté")]
    Cancelled,
}

/// Micro, haut-parleur et modèles du PC. Tous les appels bloquent.
pub trait VoiceEngine: Send + Sync {
    /// Vrai si les modèles de l'écoute sont là.
    fn is_installed(&self) -> bool;

    /// Vrai si les modèles de la parole sont là.
    fn can_speak(&self) -> bool;

    /// Vrai si le détecteur de l'appel « Nexus » est là.
    fn can_wake(&self) -> bool;

    /// Octets des modèles qui manquent.
    fn missing_bytes(&self) -> u64;

    /// Taille des modèles, en octets.
    fn total_bytes(&self) -> u64;

    /// Télécharge les modèles absents ; `progress` reçoit les octets déjà là.
    ///
    /// # Errors
    ///
    /// Réseau, disque, ou [`VoiceError::Cancelled`] après `cancel`.
    fn install(
        &self,
        progress: &(dyn Fn(u64) + Send + Sync),
        cancel: &CancellationToken,
    ) -> Result<(), VoiceError>;

    /// Ouvre le micro.
    ///
    /// # Errors
    ///
    /// Micro indisponible ou refusé.
    fn listen(&self) -> Result<Box<dyn Listening>, VoiceError>;

    /// Ouvre le micro en attente de « Nexus » ; `attentive` : le nom vient d'être dit, toute phrase est
    /// une demande.
    ///
    /// # Errors
    ///
    /// Micro indisponible ou refusé, modèles absents.
    fn wake(&self, attentive: bool, ended: WakeEnd) -> Result<Box<dyn Waking>, VoiceError>;

    /// Commence une lecture avec la voix `voice`. Seule exception : cet appel ne bloque pas, et il
    /// n'appelle pas lui-même `ended`.
    fn speak(&self, voice: u8, ended: SpeechEnd) -> Box<dyn Speaking>;
}

/// Micro ouvert. L'abandonner le ferme et oublie le son.
pub trait Listening: Send {
    /// Ferme le micro et rend le texte entendu, vide si personne n'a parlé.
    ///
    /// # Errors
    ///
    /// Modèles absents ou reconnaissance en échec.
    fn finish(self: Box<Self>) -> Result<String, VoiceError>;
}

/// Téléchargement des modèles, commun aux profils.
#[derive(Default)]
pub(crate) struct Installation {
    running: Option<CancellationToken>,
    received: u64,
    failure: Option<VoiceError>,
}

impl AppCore {
    /// État de la voix ; `shortcut` dit si le raccourci répond.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil ouvert.
    pub async fn voice_status(
        &self,
        engine: Arc<dyn VoiceEngine>,
        shortcut: bool,
    ) -> Result<VoiceStatusDto, SessionError> {
        let session = self.active().await?;
        let enabled = session.listening.is_enabled()?;
        let speech = session.speech.settings()?;
        let total_bytes = engine.total_bytes();
        let wake = session.waking.is_enabled()?;
        let (installed, can_speak, can_wake, missing_bytes) = blocking(move || {
            Ok((
                engine.is_installed(),
                engine.can_speak(),
                engine.can_wake(),
                engine.missing_bytes(),
            ))
        })
        .await?;
        let installation = lock(&self.voice_installation)?;
        Ok(VoiceStatusDto {
            enabled,
            installed,
            shortcut,
            speech: SpeechStatusDto {
                enabled: speech.enabled,
                voice: speech.voice,
                installed: can_speak,
            },
            wake: WakeStatusDto {
                enabled: wake,
                installed: can_wake,
            },
            total_bytes,
            missing_bytes,
            received_bytes: installation.running.as_ref().map(|_| installation.received),
            failure: installation
                .failure
                .map(|failure| IpcError::from(SessionError::Voice(failure)).code),
        })
    }

    /// Active ou coupe la voix du profil ouvert, PIN redemandé. La couper coupe aussi l'appel
    /// « Nexus » : réactiver la voix ne doit pas rouvrir le micro en continu sans le dire.
    ///
    /// # Errors
    ///
    /// PIN refusé ou verrouillé, ou stockage en échec.
    pub async fn set_voice_enabled(
        &self,
        pin: Option<SecretString>,
        enabled: bool,
    ) -> Result<(), SessionError> {
        let session = self.active().await?;
        let unlocked = self.unlock_again(&session.profile, pin).await?;
        self.with_registry(move |registry| {
            if !enabled {
                registry.set_wake_enabled(&unlocked, false)?;
            }
            Ok(registry.set_voice_enabled(&unlocked, enabled)?)
        })
        .await?;
        session.listening.set_enabled(enabled)?;
        if !enabled {
            session.waking.set_enabled(false)?;
            session.speech.silence()?;
        }
        tracing::info!(enabled, "voix réglée");
        Ok(())
    }

    /// Vrai si le profil ouvert peut parler à NEXUS : voix activée et modèles présents.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn voice_ready(&self, engine: Arc<dyn VoiceEngine>) -> Result<bool, SessionError> {
        let Some(session) = self.session.lock().await.clone() else {
            return Ok(false);
        };
        if !session.listening.is_enabled()? {
            return Ok(false);
        }
        blocking(move || Ok(engine.is_installed())).await
    }

    /// Télécharge les modèles et rend la main une fois fini ; sans effet si un téléchargement est
    /// en cours. Il continue si le profil se verrouille : il ne contient rien de personnel.
    ///
    /// # Errors
    ///
    /// [`SessionError::VoiceDisabled`] si le profil n'a pas activé la voix, réseau ou disque.
    pub async fn install_voice(&self, engine: Arc<dyn VoiceEngine>) -> Result<(), SessionError> {
        if !self.active().await?.listening.is_enabled()? {
            return Err(SessionError::VoiceDisabled);
        }
        let cancel = CancellationToken::new();
        {
            let mut installation = lock(&self.voice_installation)?;
            if installation.running.is_some() {
                return Ok(());
            }
            *installation = Installation {
                running: Some(cancel.clone()),
                ..Installation::default()
            };
        }
        let state = Arc::clone(&self.voice_installation);
        let installed = blocking(move || Ok(engine.install(&received_in(state), &cancel))).await;
        let mut installation = lock(&self.voice_installation)?;
        installation.running = None;
        match installed? {
            Err(VoiceError::Cancelled) | Ok(()) => Ok(()),
            Err(error) => {
                installation.failure = Some(error);
                Err(error.into())
            }
        }
    }

    /// Arrête le téléchargement en cours, s'il y en a un.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si son état est indisponible.
    pub fn cancel_voice_installation(&self) -> Result<(), SessionError> {
        if let Some(running) = &lock(&self.voice_installation)?.running {
            running.cancel();
        }
        Ok(())
    }

    /// Envoie à `sink` les étapes de chaque écoute du profil ouvert, à la place du précédent.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil ouvert.
    pub async fn watch_voice(&self, sink: VoiceSink) -> Result<(), SessionError> {
        let session = self.active().await?;
        session.listening.watch(Arc::clone(&sink))?;
        session.waking.watch(Arc::clone(&sink))?;
        session.speech.watch(sink)
    }

    /// Ferme le micro et oublie l'interface : sa page se recharge.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn unwatch_voice(&self) -> Result<(), SessionError> {
        match self.session.lock().await.clone() {
            Some(session) => {
                let waking = session.waking.unwatch();
                let microphone = session.listening.unwatch();
                waking.and(microphone).and(session.speech.unwatch())
            }
            None => Ok(()),
        }
    }

    /// Ouvre le micro, et rend le numéro de l'écoute une fois qu'il capte. Rend rien si une autre
    /// écoute est en cours, si celle-ci a été arrêtée pendant l'ouverture, ou si le micro échoue :
    /// l'interface en est alors prévenue.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil ouvert.
    pub async fn start_listening(
        &self,
        engine: Arc<dyn VoiceEngine>,
    ) -> Result<Option<u64>, SessionError> {
        let session = self.active().await?;
        let cancels = session.listening.cancels()?;
        if !session.listening.is_enabled()? {
            return refuse(&session, SessionError::VoiceDisabled);
        }
        let checked = Arc::clone(&engine);
        if !blocking(move || Ok(checked.is_installed())).await? {
            return refuse(&session, SessionError::VoiceNotInstalled);
        }
        let Some(id) = session.listening.begin(cancels)? else {
            return Ok(None);
        };
        // NEXUS se tait quand on lui parle, et le micro ne l'entend pas. Une lecture qui commence
        // maintenant voit l'écoute et se tait d'elle-même.
        session.speech.silence()?;
        session.waking.forget()?;
        match blocking(move || Ok(engine.listen()?)).await {
            Ok(listening) => Ok(session.listening.opened(id, listening)?.then_some(id)),
            Err(error) => {
                session.listening.end(id, failed(error))?;
                Ok(None)
            }
        }
    }

    /// Ferme le micro et envoie le texte entendu à l'interface. `only` limite l'effet à cette
    /// écoute ; sans écoute en cours, ne fait rien.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil ouvert.
    pub async fn finish_listening(&self, only: Option<u64>) -> Result<(), SessionError> {
        self.write_down(only, false).await
    }

    /// Ferme le micro de l'écoute `id`, arrivée à sa durée maximale. Personne n'a dit avoir fini :
    /// l'interface garde le texte sans l'envoyer.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil ouvert.
    pub async fn expire_listening(&self, id: u64) -> Result<(), SessionError> {
        self.write_down(Some(id), true).await
    }

    async fn write_down(&self, only: Option<u64>, cut_short: bool) -> Result<(), SessionError> {
        let session = self.active().await?;
        let Some((id, listening)) = session.listening.release(only)? else {
            return Ok(());
        };
        let event = match blocking(move || Ok(listening.finish()?)).await {
            Ok(text) if text.trim().is_empty() => VoiceEventDto::Stopped {
                reason: VoiceStopReason::NothingHeard,
            },
            Ok(text) => VoiceEventDto::Heard { text, cut_short },
            Err(error) => failed(error),
        };
        session.listening.end(id, event)
    }

    /// Ferme le micro et oublie ce qu'il a capté.
    ///
    /// # Errors
    ///
    /// [`SessionError::Internal`] si l'état de la session est indisponible.
    pub async fn cancel_listening(&self) -> Result<(), SessionError> {
        match self.session.lock().await.clone() {
            Some(session) => session.listening.cancel(),
            None => Ok(()),
        }
    }
}

fn received_in(state: Arc<Mutex<Installation>>) -> impl Fn(u64) + Send + Sync {
    move |bytes| match lock(&state) {
        Ok(mut installation) => installation.received = bytes,
        Err(error) => tracing::warn!(%error, "avancement du téléchargement non enregistré"),
    }
}

fn failed(error: SessionError) -> VoiceEventDto {
    VoiceEventDto::Failed {
        code: IpcError::from(error).code,
    }
}

fn refuse(session: &Session, error: SessionError) -> Result<Option<u64>, SessionError> {
    session.listening.refuse(failed(error))?;
    Ok(None)
}
