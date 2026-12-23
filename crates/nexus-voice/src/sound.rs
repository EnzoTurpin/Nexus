//! Son capté, gardé en mémoire le temps de l'écrire en texte.

/// Durée maximale d'un message dicté : au-delà, la suite n'est plus gardée.
pub const MAX_SECONDS: u32 = 60;

/// En dessous, la touche a été relâchée trop vite pour dire un mot.
const MIN_MILLIS: usize = 300;

/// En dessous de ce niveau, le micro est coupé ou muet.
const SILENCE: f32 = 0.001;

/// Son sur une seule voie. Son `Debug` n'en montre que la durée.
pub struct Sound {
    samples: Vec<f32>,
    sample_rate: u32,
}

impl Sound {
    /// Son vide à `sample_rate` échantillons par seconde.
    #[must_use]
    pub const fn new(sample_rate: u32) -> Self {
        Self {
            samples: Vec::new(),
            sample_rate,
        }
    }

    /// Ajoute `frames`, dont les voies sont entrelacées, en les ramenant à une seule. Au-delà de
    /// [`MAX_SECONDS`], le son est ignoré.
    pub fn push(&mut self, frames: impl IntoIterator<Item = f32>, channels: u16) {
        let limit = self.sample_rate as usize * MAX_SECONDS as usize;
        let mut mixed = 0.0;
        let mut seen: u16 = 0;
        for sample in frames {
            if self.samples.len() >= limit {
                return;
            }
            mixed += sample;
            seen += 1;
            if seen >= channels {
                self.samples.push(mixed / f32::from(seen));
                mixed = 0.0;
                seen = 0;
            }
        }
    }

    /// Échantillons captés.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Échantillons par seconde.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Vrai si le son est trop court ou trop faible pour contenir une parole.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let shortest = self.sample_rate as usize * MIN_MILLIS / 1000;
        self.samples.len() < shortest || self.samples.iter().all(|sample| sample.abs() < SILENCE)
    }
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Sound({} échantillons)", self.samples.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    fn sound(level: f32, samples: usize) -> Sound {
        let mut sound = Sound::new(RATE);
        sound.push(std::iter::repeat_n(level, samples), 1);
        sound
    }

    #[test]
    fn should_average_channels_when_sound_is_stereo() {
        // Arrange
        let mut sound = Sound::new(RATE);

        // Act
        sound.push([0.0, 1.0, 0.5, 0.5], 2);

        // Assert
        assert_eq!(sound.samples(), [0.5, 0.5]);
    }

    #[test]
    fn should_stop_growing_when_longest_message_reached() {
        // Arrange
        let longest = (RATE * MAX_SECONDS) as usize;

        // Act
        let sound = sound(0.5, longest + 10);

        // Assert
        assert_eq!(sound.samples().len(), longest);
    }

    #[test]
    fn should_be_empty_when_key_released_at_once() {
        // Act
        let empty = sound(0.5, 299).is_empty();

        // Assert
        assert!(empty);
    }

    #[test]
    fn should_be_empty_when_microphone_muted() {
        // Act
        let empty = sound(0.0, 2_000).is_empty();

        // Assert
        assert!(empty);
    }

    #[test]
    fn should_not_be_empty_when_someone_speaks() {
        // Act
        let empty = sound(0.2, 300).is_empty();

        // Assert
        assert!(!empty);
    }

    #[test]
    fn should_hide_samples_when_debugged() {
        // Act
        let shown = format!("{:?}", sound(0.25, 2));

        // Assert
        assert_eq!(shown, "Sound(2 échantillons)");
    }
}
