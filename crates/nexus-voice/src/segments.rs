//! Découpe d'un son continu en phrases, par le détecteur de parole Silero.

use std::collections::VecDeque;
use std::ops::Range;

use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

use crate::error::VoiceError;
use crate::models::ModelStore;
use crate::sound::Sound;

/// Échantillons par seconde attendus par le détecteur.
pub(crate) const RATE: u32 = 16_000;

/// Durée d'une phrase au plus ; au-delà, elle est coupée.
const LONGEST_SECONDS: f32 = 20.0;

/// Silence qui termine une phrase.
const PAUSE_SECONDS: f32 = 0.6;

/// Échantillons analysés à la fois, imposés par le modèle.
const WINDOW: i32 = 512;

/// Son gardé avant le début détecté : le « N » de « Nexus » est faible, et serait coupé.
const LEAD: usize = 4_800;

/// Son récent gardé en mémoire : la plus longue phrase, sa fin et son avance.
const KEPT: usize = 25 * RATE as usize;

/// Dernières secondes d'un son continu, chaque échantillon repéré par son rang.
#[derive(Default)]
struct Recent {
    samples: VecDeque<f32>,
    /// Échantillons déjà oubliés.
    forgotten: usize,
}

impl Recent {
    fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
        let excess = self.samples.len().saturating_sub(KEPT);
        self.samples.drain(..excess);
        self.forgotten += excess;
    }

    fn total(&self) -> usize {
        self.forgotten + self.samples.len()
    }

    /// Son de `range`, sans ce qui est déjà oublié.
    fn cut(&self, range: Range<usize>) -> Sound {
        let start = range.start.saturating_sub(self.forgotten);
        let length = range
            .end
            .saturating_sub(self.forgotten)
            .saturating_sub(start);
        let mut sound = Sound::new(RATE);
        sound.push(self.samples.iter().skip(start).take(length).copied(), 1);
        sound
    }
}

/// Une phrase, et le rang de son premier échantillon.
pub(crate) struct Sentence {
    pub(crate) start: usize,
    pub(crate) sound: Sound,
}

pub(crate) struct Segments {
    detector: VoiceActivityDetector,
    recent: Recent,
}

impl Segments {
    /// Vérifie le détecteur de `store`, puis le charge.
    pub(crate) fn load(store: &ModelStore) -> Result<Self, VoiceError> {
        store.verify()?;
        let model = store.folder().join("silero_vad.onnx").into_os_string();
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(model.into_string().map_err(|_| VoiceError::Recognition)?),
                threshold: 0.5,
                min_silence_duration: PAUSE_SECONDS,
                min_speech_duration: 0.25,
                window_size: WINDOW,
                max_speech_duration: LONGEST_SECONDS,
            },
            sample_rate: RATE.cast_signed(),
            num_threads: 1,
            ..VadModelConfig::default()
        };
        let detector = VoiceActivityDetector::create(&config, LONGEST_SECONDS + 10.0)
            .ok_or(VoiceError::Recognition)?;
        Ok(Self {
            detector,
            recent: Recent::default(),
        })
    }

    pub(crate) fn push(&mut self, samples: &[f32]) {
        self.recent.push(samples);
        self.detector.accept_waveform(samples);
    }

    /// Phrase terminée la plus ancienne.
    pub(crate) fn next(&mut self) -> Option<Sentence> {
        let segment = self.detector.front()?;
        let start = usize::try_from(segment.start()).unwrap_or_default();
        let end = start + segment.samples().len();
        drop(segment);
        self.detector.pop();
        Some(Sentence {
            start,
            sound: self.recent.cut(start.saturating_sub(LEAD)..end),
        })
    }

    /// Vrai si quelqu'un parle en ce moment.
    pub(crate) fn is_speech(&self) -> bool {
        self.detector.detected()
    }

    /// Échantillons reçus depuis le début.
    pub(crate) fn total(&self) -> usize {
        self.recent.total()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cut_asked_range_when_sound_is_recent() {
        // Arrange
        let mut recent = Recent::default();
        recent.push(&[0.1, 0.2, 0.3, 0.4]);

        // Act
        let sound = recent.cut(1..3);

        // Assert
        assert_eq!(sound.samples(), [0.2, 0.3]);
    }

    #[test]
    fn should_forget_oldest_sound_when_memory_is_full() {
        // Arrange
        let mut recent = Recent::default();
        recent.push(&vec![0.0; KEPT]);

        // Act
        recent.push(&[0.5, 0.6]);

        // Assert
        assert_eq!((recent.samples.len(), recent.total()), (KEPT, KEPT + 2));
        assert_eq!(recent.cut(KEPT..KEPT + 2).samples(), [0.5, 0.6]);
    }

    #[test]
    fn should_keep_only_known_part_when_range_is_partly_forgotten() {
        // Arrange
        let mut recent = Recent::default();
        recent.push(&vec![0.0; KEPT]);
        recent.push(&[0.5, 0.6]);

        // Act
        let sound = recent.cut(0..4);

        // Assert
        assert_eq!(sound.samples().len(), 2);
    }
}
