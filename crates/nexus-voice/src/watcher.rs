//! Micro ouvert en continu, en attente de « Nexus » (ADR-0020, D13). Chaque phrase est écrite en
//! texte sur le PC ; celle qui n'appelle pas NEXUS est oubliée aussitôt.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use cpal::Stream;
use sherpa_onnx::LinearResampler;

use crate::call::{Call, call_in};
use crate::error::VoiceError;
use crate::microphone::open_input;
use crate::models::ModelStore;
use crate::segments::{RATE, Segments};
use crate::sound::Sound;

/// Après « Nexus », temps laissé pour commencer sa demande.
const ATTENTION_SECONDS: usize = 8;

/// Après « Nexus », son écouté encore avant de le tenir pour dit seul : une demande qui suit une courte
/// hésitation se perdrait pendant que le micro se ferme et se rouvre. S'ajoute à la pause qui termine
/// une phrase. Le détecteur ne signale la parole qu'environ 0,3 seconde après son début.
const FOLLOW: usize = RATE as usize * 4 / 5;

/// Un micro branché livre du son en continu, même en silence : au-delà, il a disparu.
const LOST: Duration = Duration::from_secs(5);

/// Morceaux de son en attente ; une phrase longue à écrire en accumule quelques centaines.
const QUEUE: usize = 2_000;

/// Micro ouvert en attente d'un appel. L'abandonner le ferme et oublie le son, sans bloquer.
pub struct Watcher {
    /// Fermé en premier : il alimente le fil d'écoute, qui s'arrête sans lui.
    _stream: Stream,
    stopped: Arc<AtomicBool>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}

impl Watcher {
    /// Ouvre le micro et attend un appel. `write` écrit une phrase en texte. `ended` reçoit, une
    /// seule fois et depuis un autre fil, l'appel entendu, ou rien si personne n'a parlé après
    /// « Nexus » (`attentive`) ; jamais si l'écoute a été abandonnée.
    ///
    /// # Errors
    ///
    /// Micro indisponible ou refusé, détecteur absent ou modifié.
    pub fn start(
        store: &ModelStore,
        attentive: bool,
        write: impl Fn(&Sound) -> Result<String, VoiceError> + Send + 'static,
        ended: impl FnOnce(Result<Option<Call>, VoiceError>) + Send + 'static,
    ) -> Result<Self, VoiceError> {
        let segments = Segments::load(store)?;
        let (sender, receiver) = sync_channel(QUEUE);
        let mut rate = 0;
        let stream = open_input(|input_rate| {
            rate = input_rate;
            forward_to(sender)
        })?;
        let resampler = LinearResampler::create(rate.cast_signed(), RATE.cast_signed())
            .ok_or(VoiceError::Recognition)?;
        let stopped = Arc::new(AtomicBool::new(false));
        let mut ear = Ear {
            segments,
            resampler,
            attention: Attention::new(attentive),
            write,
            stopped: Arc::clone(&stopped),
        };
        std::thread::spawn(move || {
            let outcome = ear.wait(&receiver);
            if !ear.stopped.load(Ordering::Acquire) {
                ended(outcome);
            }
        });
        Ok(Self {
            _stream: stream,
            stopped,
        })
    }
}

/// Transmet le son au fil d'écoute, ramené à une voie, sans jamais retenir le pilote du micro.
fn forward_to(
    sender: SyncSender<Vec<f32>>,
) -> impl FnMut(&mut dyn Iterator<Item = f32>, u16) + Send + 'static {
    move |frames, channels| {
        let samples = mono(frames, channels);
        match sender.try_send(samples) {
            // L'écoute vient de s'arrêter : le flux va se fermer.
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(_)) => tracing::debug!("son ignoré : écoute en retard"),
        }
    }
}

/// Moyenne des voies de chaque instant.
fn mono(frames: &mut dyn Iterator<Item = f32>, channels: u16) -> Vec<f32> {
    let mut samples = Vec::new();
    while let Some(first) = frames.next() {
        let others = usize::from(channels.saturating_sub(1));
        let sum: f32 = first + frames.take(others).sum::<f32>();
        samples.push(sum / f32::from(channels.max(1)));
    }
    samples
}

/// Ce que l'oreille attend : le nom, ou la demande qui le suit.
struct Attention {
    /// Le nom a été dit avant l'ouverture du micro.
    called: bool,
    /// Échantillons reçus quand le nom a été entendu.
    named_at: Option<usize>,
}

impl Attention {
    const fn new(called: bool) -> Self {
        Self {
            called,
            named_at: None,
        }
    }

    /// Appel que `text` conclut. `start` : premier échantillon de la phrase ; `total` : échantillons
    /// reçus. Un premier « Nexus » seul ne conclut rien : la demande peut suivre.
    fn hear(&mut self, text: &str, start: usize, total: usize) -> Option<Call> {
        let named = self.named_at.is_some();
        match call_in(text, named || (self.called && in_time(start))) {
            Some(Call::Name) if !named => {
                self.named_at = Some(total);
                None
            }
            // Un bruit après le nom n'efface pas l'appel.
            None => self.name(),
            call => call,
        }
    }

    /// Vrai si le temps laissé pour parler est passé, une fois `total` échantillons reçus.
    fn is_over(&self, total: usize) -> bool {
        self.named_at
            .map_or(self.called && !in_time(total), |at| total >= at + FOLLOW)
    }

    /// Le nom, s'il a été entendu depuis l'ouverture du micro.
    fn name(&self) -> Option<Call> {
        self.named_at.map(|_| Call::Name)
    }
}

struct Ear<W> {
    segments: Segments,
    resampler: LinearResampler,
    attention: Attention,
    write: W,
    stopped: Arc<AtomicBool>,
}

impl<W: Fn(&Sound) -> Result<String, VoiceError>> Ear<W> {
    fn wait(&mut self, receiver: &Receiver<Vec<f32>>) -> Result<Option<Call>, VoiceError> {
        loop {
            let samples = receiver.recv_timeout(LOST).map_err(|_| {
                tracing::debug!("plus de son du micro");
                VoiceError::Microphone
            })?;
            self.segments
                .push(&self.resampler.resample(&samples, false));
            while let Some(sentence) = self.segments.next() {
                if self.stopped.load(Ordering::Acquire) {
                    return Ok(None);
                }
                let text = (self.write)(&sentence.sound)?;
                let total = self.segments.total();
                if let Some(call) = self.attention.hear(&text, sentence.start, total) {
                    return Ok(Some(call));
                }
            }
            if !self.segments.is_speech() && self.attention.is_over(self.segments.total()) {
                return Ok(self.attention.name());
            }
        }
    }
}

/// Vrai si l'échantillon `rank` tombe dans le temps laissé après « Nexus ».
const fn in_time(rank: usize) -> bool {
    rank < ATTENTION_SECONDS * RATE as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_average_channels_when_microphone_is_stereo() {
        // Arrange
        let mut frames = [0.0, 1.0, 0.5, 0.5].into_iter();

        // Act
        let samples = mono(&mut frames, 2);

        // Assert
        assert_eq!(samples, [0.5, 0.5]);
    }

    #[test]
    fn should_leave_eight_seconds_when_name_was_said() {
        // Arrange
        let last = 8 * 16_000 - 1;

        // Act
        let accepted = [last, last + 1].map(in_time);

        // Assert
        assert_eq!(accepted, [true, false]);
    }

    /// Oreille qui vient d'entendre « Nexus », une seconde après l'ouverture du micro.
    fn named() -> Attention {
        let mut attention = Attention::new(false);
        assert_eq!(attention.hear("Nexus.", 0, 16_000), None);
        attention
    }

    #[test]
    fn should_take_next_sentence_as_request_when_it_follows_name() {
        // Arrange
        let mut attention = named();

        // Act
        let call = attention.hear("Quelle heure est-il ?", 20_000, 50_000);

        // Assert
        let request = Call::Request("Quelle heure est-il ?".to_owned());
        assert_eq!(call, Some(request));
    }

    #[test]
    fn should_keep_call_when_only_noise_follows_name() {
        // Arrange
        let mut attention = named();

        // Act
        let call = attention.hear("...", 20_000, 30_000);

        // Assert
        assert_eq!(call, Some(Call::Name));
    }

    #[test]
    fn should_answer_shortly_after_when_nothing_follows_name() {
        // Arrange
        let attention = named();

        // Act
        let over = [28_799, 28_800].map(|total| attention.is_over(total));

        // Assert
        assert_eq!(over, [false, true]);
        assert_eq!(attention.name(), Some(Call::Name));
    }

    #[test]
    fn should_never_give_up_when_name_is_awaited() {
        // Arrange
        let mut attention = Attention::new(false);

        // Act
        let call = attention.hear("Il fait beau.", 0, 16_000);

        // Assert
        assert_eq!(call, None);
        assert!(!attention.is_over(usize::MAX));
    }

    #[test]
    fn should_hear_nothing_when_nobody_speaks_after_answer() {
        // Arrange
        let attention = Attention::new(true);

        // Act
        let over = attention.is_over(8 * 16_000);

        // Assert
        assert!(over);
        assert_eq!(attention.name(), None);
    }
}
