//! Haut-parleur par défaut de Windows, ouvert seulement pendant une lecture.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, SupportedStreamConfig};
use sherpa_onnx::LinearResampler;

use crate::error::VoiceError;
use crate::reader::Output;
use crate::sound::Sound;

/// Pause après chaque phrase.
const PAUSE_MILLIS: u32 = 180;

/// Avance maximale du calcul sur le son joué.
const MAX_AHEAD_SECONDS: usize = 20;

/// Attente entre deux regards sur la file.
const POLL: Duration = Duration::from_millis(20);

/// Regards sans progrès avant de conclure que le haut-parleur ne joue plus, soit deux secondes.
const STALLED_POLLS: u32 = 100;

/// Temps laissé à Windows pour jouer ce qu'il a déjà reçu.
const TAIL: Duration = Duration::from_millis(250);

/// Son en attente, partagé avec le fil audio.
struct Playing {
    queue: Mutex<VecDeque<f32>>,
    /// Coupe le son sur-le-champ, sans attendre la fin de la phrase.
    silence: Arc<AtomicBool>,
    failed: AtomicBool,
}

impl Playing {
    fn waiting(&self) -> usize {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Attend qu'il ne reste que `limit` échantillons à jouer, ou que la lecture soit coupée.
    fn wait_until(&self, limit: usize) -> Result<(), VoiceError> {
        let mut left = self.waiting();
        let mut stalled = 0;
        while left > limit && !self.silence.load(Ordering::Acquire) {
            std::thread::sleep(POLL);
            let now = self.waiting();
            stalled = if now == left { stalled + 1 } else { 0 };
            if stalled > STALLED_POLLS || self.failed.load(Ordering::Acquire) {
                return Err(VoiceError::Loudspeaker);
            }
            left = now;
        }
        Ok(())
    }

    /// Remplit `frames`, avec le même son sur chaque voie, puis du silence.
    fn fill<T: SizedSample + FromSample<f32>>(&self, frames: &mut [T], channels: usize) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if self.silence.load(Ordering::Acquire) {
            queue.clear();
        }
        for frame in frames.chunks_mut(channels.max(1)) {
            let sample = queue.pop_front().unwrap_or_default();
            frame.fill(T::from_sample_(sample));
        }
    }
}

/// Haut-parleur ouvert. L'abandonner coupe le son.
pub struct Loudspeaker {
    _stream: Stream,
    playing: Arc<Playing>,
    sample_rate: u32,
}

impl Loudspeaker {
    /// Ouvre le haut-parleur par défaut ; `silence` le fait taire.
    ///
    /// # Errors
    ///
    /// [`VoiceError::Loudspeaker`] sans sortie utilisable.
    pub fn open(silence: Arc<AtomicBool>) -> Result<Self, VoiceError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(VoiceError::Loudspeaker)?;
        let config = device
            .default_output_config()
            .map_err(|error| refused(&error))?;
        let playing = Arc::new(Playing {
            queue: Mutex::default(),
            silence,
            failed: AtomicBool::new(false),
        });
        let stream = match config.sample_format() {
            SampleFormat::F32 => play::<f32>(&device, &config, &playing),
            SampleFormat::I16 => play::<i16>(&device, &config, &playing),
            SampleFormat::I32 => play::<i32>(&device, &config, &playing),
            format => {
                tracing::warn!(?format, "format du haut-parleur non pris en charge");
                Err(VoiceError::Loudspeaker)
            }
        }?;
        stream.play().map_err(|error| refused(&error))?;
        Ok(Self {
            _stream: stream,
            playing,
            sample_rate: config.sample_rate(),
        })
    }

    fn at_own_rate(&self, sound: &Sound) -> Result<Vec<f32>, VoiceError> {
        if sound.sample_rate() == self.sample_rate {
            return Ok(sound.samples().to_vec());
        }
        let rate = |rate: u32| i32::try_from(rate).map_err(|_| VoiceError::Loudspeaker);
        LinearResampler::create(rate(sound.sample_rate())?, rate(self.sample_rate)?)
            .map(|resampler| resampler.resample(sound.samples(), true))
            .ok_or(VoiceError::Loudspeaker)
    }
}

impl Output for Loudspeaker {
    fn play(&mut self, sound: &Sound) -> Result<(), VoiceError> {
        // Sortie débranchée ou changée : inutile de fabriquer la suite.
        if self.playing.failed.load(Ordering::Acquire) {
            return Err(VoiceError::Loudspeaker);
        }
        let samples = self.at_own_rate(sound)?;
        let pause = self.sample_rate as usize * PAUSE_MILLIS as usize / 1000;
        let mut queue = self
            .playing
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        queue.extend(samples);
        queue.extend(std::iter::repeat_n(0.0, pause));
        drop(queue);
        self.playing
            .wait_until(self.sample_rate as usize * MAX_AHEAD_SECONDS)
    }

    fn wait_end(&mut self) -> Result<(), VoiceError> {
        self.playing.wait_until(0)?;
        if !self.playing.silence.load(Ordering::Acquire) {
            std::thread::sleep(TAIL);
        }
        Ok(())
    }
}

fn play<T>(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    playing: &Arc<Playing>,
) -> Result<Stream, VoiceError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels());
    let filled = Arc::clone(playing);
    let watched = Arc::clone(playing);
    device
        .build_output_stream(
            (*config).into(),
            move |frames: &mut [T], _| filled.fill(frames, channels),
            move |error| {
                let kind = error.kind();
                tracing::warn!(?kind, "incident du haut-parleur");
                // Un accroc dans le son n'empêche pas de continuer.
                if kind != cpal::ErrorKind::Xrun {
                    watched.failed.store(true, Ordering::Release);
                }
            },
            None,
        )
        .map_err(|error| refused(&error))
}

/// Ne garde que la nature de l'erreur : son texte peut citer le nom du matériel.
fn refused(error: &cpal::Error) -> VoiceError {
    tracing::warn!(kind = ?error.kind(), "haut-parleur indisponible");
    VoiceError::Loudspeaker
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(samples: &[f32], silent: bool) -> Playing {
        Playing {
            queue: Mutex::new(samples.iter().copied().collect()),
            silence: Arc::new(AtomicBool::new(silent)),
            failed: AtomicBool::new(false),
        }
    }

    #[test]
    fn should_play_same_sound_on_each_channel_then_silence() {
        // Arrange
        let playing = playing(&[0.5, -0.5], false);
        let mut frames = [1.0_f32; 6];

        // Act
        playing.fill(&mut frames, 2);

        // Assert
        assert_eq!(frames, [0.5, 0.5, -0.5, -0.5, 0.0, 0.0]);
    }

    #[test]
    fn should_not_wait_when_little_sound_is_ahead() {
        // Arrange
        let playing = playing(&[0.5; 8], false);

        // Act
        let waited = playing.wait_until(8);

        // Assert
        assert_eq!((waited, playing.waiting()), (Ok(()), 8));
    }

    #[test]
    fn should_stop_waiting_when_loudspeaker_fails() {
        // Arrange
        let playing = playing(&[0.5; 8], false);
        playing.failed.store(true, Ordering::Release);

        // Act
        let waited = playing.wait_until(0);

        // Assert
        assert_eq!(waited, Err(VoiceError::Loudspeaker));
    }

    #[test]
    fn should_drop_waiting_sound_when_silenced() {
        // Arrange
        let playing = playing(&[0.5; 8], true);
        let mut frames = [1.0_f32; 2];

        // Act
        playing.fill(&mut frames, 1);

        // Assert
        assert_eq!((frames, playing.waiting()), ([0.0, 0.0], 0));
    }
}
