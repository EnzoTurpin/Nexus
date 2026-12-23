//! Une écoute à la fois (ADR-0020) : ouverture du micro, captation, écriture. Chaque écoute porte
//! un numéro ; annulée ou remplacée, elle ne peut plus rien envoyer à l'interface.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::core::lock;
use crate::error::SessionError;
use crate::ipc::{VoiceEventDto, VoiceStopReason};
use crate::voice::{Listening, VoiceSink};

/// Écoute relâchée : son numéro et son micro, à fermer.
type Released = (u64, Box<dyn Listening>);

/// Écoute du profil ouvert, fermée avec sa session.
pub(crate) struct ListeningDesk {
    desk: Mutex<Desk>,
    /// Dernier numéro donné, commun aux sessions : la durée maximale d'une écoute passée ne coupe
    /// jamais celle d'une session suivante.
    ids: Arc<AtomicU64>,
}

#[derive(Default)]
struct Desk {
    enabled: bool,
    closed: bool,
    sink: Option<VoiceSink>,
    phase: Phase,
    /// Nombre d'annulations : une écoute demandée avant la dernière ne s'ouvre plus.
    cancels: u64,
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Opening(u64),
    Listening(u64, Box<dyn Listening>),
    Writing(u64),
}

impl Phase {
    const fn id(&self) -> Option<u64> {
        match self {
            Self::Idle => None,
            Self::Opening(id) | Self::Listening(id, _) | Self::Writing(id) => Some(*id),
        }
    }
}

impl Desk {
    fn emit(&self, event: VoiceEventDto) {
        if let Some(sink) = &self.sink {
            sink(event);
        }
    }

    /// Passe au repos et rend l'écoute interrompue : le micro se ferme quand elle est abandonnée.
    fn rest(&mut self, event: VoiceEventDto) -> Phase {
        let previous = std::mem::take(&mut self.phase);
        self.emit(event);
        previous
    }
}

const fn stopped(reason: VoiceStopReason) -> VoiceEventDto {
    VoiceEventDto::Stopped { reason }
}

impl ListeningDesk {
    pub(crate) fn new(ids: Arc<AtomicU64>) -> Self {
        Self {
            desk: Mutex::default(),
            ids,
        }
    }

    /// Branche l'interface, qui montre quand le micro est ouvert. Une écoute en cours s'arrête : la
    /// nouvelle interface ne l'a pas vue commencer.
    pub(crate) fn watch(&self, sink: VoiceSink) -> Result<(), SessionError> {
        self.unwatch()?;
        let mut desk = lock(&self.desk)?;
        if desk.closed {
            return Err(SessionError::NoActiveProfile);
        }
        desk.sink = Some(sink);
        Ok(())
    }

    /// Oublie l'interface, dont la page disparaît, et ferme le micro.
    pub(crate) fn unwatch(&self) -> Result<(), SessionError> {
        self.cancel()?;
        let mut desk = lock(&self.desk)?;
        desk.sink = None;
        // Une écoute a pu commencer depuis l'annulation.
        let late = std::mem::take(&mut desk.phase);
        drop(desk);
        drop(late);
        Ok(())
    }

    /// À lire au début d'une demande, pour [`Self::begin`].
    pub(crate) fn cancels(&self) -> Result<u64, SessionError> {
        Ok(lock(&self.desk)?.cancels)
    }

    pub(crate) fn is_enabled(&self) -> Result<bool, SessionError> {
        let desk = lock(&self.desk)?;
        Ok(desk.enabled && !desk.closed)
    }

    /// Vrai si la voix est activée et qu'aucune écoute n'est en cours.
    pub(crate) fn is_idle(&self) -> Result<bool, SessionError> {
        let desk = lock(&self.desk)?;
        Ok(desk.enabled && !desk.closed && desk.phase.id().is_none())
    }

    /// Vrai si NEXUS peut parler : voix activée, et aucun micro qui l'entendrait.
    pub(crate) fn allows_speech(&self) -> Result<bool, SessionError> {
        let desk = lock(&self.desk)?;
        let open = matches!(desk.phase, Phase::Opening(_) | Phase::Listening(..));
        Ok(desk.enabled && !desk.closed && !open)
    }

    /// Active la voix, ou la coupe avec l'écoute en cours.
    pub(crate) fn set_enabled(&self, enabled: bool) -> Result<(), SessionError> {
        lock(&self.desk)?.enabled = enabled;
        if !enabled {
            self.cancel()?;
        }
        Ok(())
    }

    /// Réserve une écoute ; rien si une autre est en cours, ou si aucune interface ne peut
    /// montrer que le micro est ouvert, ou si une annulation est passée depuis `cancels`.
    pub(crate) fn begin(&self, cancels: u64) -> Result<Option<u64>, SessionError> {
        let mut desk = lock(&self.desk)?;
        let allowed = desk.enabled && !desk.closed && desk.cancels == cancels;
        if !allowed || desk.sink.is_none() || desk.phase.id().is_some() {
            return Ok(None);
        }
        let id = self.ids.fetch_add(1, Ordering::Relaxed) + 1;
        desk.phase = Phase::Opening(id);
        desk.emit(VoiceEventDto::Opening);
        Ok(Some(id))
    }

    /// Le micro de l'écoute `id` est ouvert ; faux si elle a été arrêtée entre-temps, et le micro
    /// se referme alors.
    pub(crate) fn opened(
        &self,
        id: u64,
        listening: Box<dyn Listening>,
    ) -> Result<bool, SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.phase.id() != Some(id) {
            drop(desk);
            drop(listening);
            return Ok(false);
        }
        desk.phase = Phase::Listening(id, listening);
        desk.emit(VoiceEventDto::Listening);
        Ok(true)
    }

    /// Fin de la parole : rend l'écoute à écrire en texte. `only` limite l'effet à cette écoute.
    pub(crate) fn release(&self, only: Option<u64>) -> Result<Option<Released>, SessionError> {
        let mut desk = lock(&self.desk)?;
        if only.is_some() && desk.phase.id() != only {
            return Ok(None);
        }
        match std::mem::take(&mut desk.phase) {
            Phase::Listening(id, listening) => {
                desk.phase = Phase::Writing(id);
                desk.emit(VoiceEventDto::Writing);
                Ok(Some((id, listening)))
            }
            Phase::Opening(_) => {
                desk.emit(stopped(VoiceStopReason::TooShort));
                Ok(None)
            }
            other => {
                desk.phase = other;
                Ok(None)
            }
        }
    }

    /// Termine l'écoute `id` sur `event`, sauf si elle a été annulée entre-temps.
    pub(crate) fn end(&self, id: u64, event: VoiceEventDto) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        if desk.phase.id() == Some(id) {
            drop(desk.rest(event));
        }
        Ok(())
    }

    /// Prévient l'interface d'un échec avant toute écoute.
    pub(crate) fn refuse(&self, event: VoiceEventDto) -> Result<(), SessionError> {
        lock(&self.desk)?.emit(event);
        Ok(())
    }

    /// Oublie l'écoute en cours, sans rien en écrire.
    pub(crate) fn cancel(&self) -> Result<(), SessionError> {
        let mut desk = lock(&self.desk)?;
        desk.cancels += 1;
        if desk.phase.id().is_none() {
            return Ok(());
        }
        let interrupted = desk.rest(stopped(VoiceStopReason::Cancelled));
        // Fermer le micro attend son fil : hors du verrou.
        drop(desk);
        drop(interrupted);
        Ok(())
    }

    /// Ferme la voix avec la session : plus aucune écoute, plus aucun événement.
    pub(crate) fn close(&self) -> Result<(), SessionError> {
        lock(&self.desk)?.closed = true;
        self.unwatch()
    }
}
