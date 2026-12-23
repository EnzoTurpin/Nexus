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
            attentive,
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

struct Ear<W> {
    segments: Segments,
    resampler: LinearResampler,
    attentive: bool,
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
                let attentive = self.attentive && in_time(sentence.start);
                let text = (self.write)(&sentence.sound)?;
                if let Some(call) = call_in(&text, attentive) {
                    return Ok(Some(call));
                }
            }
            if self.attentive && !in_time(self.segments.total()) && !self.segments.is_speech() {
                return Ok(None);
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
}
