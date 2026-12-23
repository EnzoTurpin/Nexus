//! Micro par défaut de Windows.

use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, SupportedStreamConfig};

use crate::error::VoiceError;
use crate::sound::Sound;

/// Micro ouvert. L'abandonner le ferme et oublie le son.
pub struct Microphone {
    stream: Stream,
    sound: Arc<Mutex<Sound>>,
}

impl Microphone {
    /// Ouvre le micro par défaut et commence à capter. Bloquant, de l'ordre du dixième de seconde.
    ///
    /// # Errors
    ///
    /// [`VoiceError::Microphone`] sans micro utilisable, [`VoiceError::MicrophoneDenied`] si
    /// Windows le refuse à NEXUS.
    pub fn open() -> Result<Self, VoiceError> {
        let sound = Arc::new(Mutex::new(Sound::new(0)));
        let stream = open_input(|rate| {
            *sound.lock().unwrap_or_else(PoisonError::into_inner) = Sound::new(rate);
            let sound = Arc::clone(&sound);
            move |frames: &mut dyn Iterator<Item = f32>, channels| {
                let mut sound = sound.lock().unwrap_or_else(PoisonError::into_inner);
                sound.push(frames, channels);
            }
        })?;
        Ok(Self { stream, sound })
    }

    /// Ferme le micro et rend ce qu'il a capté.
    #[must_use]
    pub fn close(self) -> Sound {
        drop(self.stream);
        let mut sound = self.sound.lock().unwrap_or_else(PoisonError::into_inner);
        let rate = sound.sample_rate();
        std::mem::replace(&mut *sound, Sound::new(rate))
    }
}

/// Ouvre le micro par défaut. `sink` reçoit le nombre d'échantillons par seconde et rend ce qui
/// traite le son, voies entrelacées, à mesure qu'il arrive.
pub(crate) fn open_input<F>(sink: impl FnOnce(u32) -> F) -> Result<Stream, VoiceError>
where
    F: FnMut(&mut dyn Iterator<Item = f32>, u16) + Send + 'static,
{
    let device = cpal::default_host()
        .default_input_device()
        .ok_or(VoiceError::Microphone)?;
    let config = device
        .default_input_config()
        .map_err(|error| refused(&error))?;
    let sink = sink(config.sample_rate());
    let stream = match config.sample_format() {
        SampleFormat::F32 => capture::<f32, F>(&device, &config, sink),
        SampleFormat::I16 => capture::<i16, F>(&device, &config, sink),
        SampleFormat::I32 => capture::<i32, F>(&device, &config, sink),
        format => {
            tracing::warn!(?format, "format du micro non pris en charge");
            Err(VoiceError::Microphone)
        }
    }?;
    stream.play().map_err(|error| refused(&error))?;
    Ok(stream)
}

fn capture<T, F>(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    mut sink: F,
) -> Result<Stream, VoiceError>
where
    T: SizedSample,
    f32: FromSample<T>,
    F: FnMut(&mut dyn Iterator<Item = f32>, u16) + Send + 'static,
{
    let channels = config.channels();
    device
        .build_input_stream(
            (*config).into(),
            move |frames: &[T], _| {
                let mut frames = frames
                    .iter()
                    .map(|sample| <f32 as FromSample<T>>::from_sample_(*sample));
                sink(&mut frames, channels);
            },
            // Le son déjà capté reste utilisable : l'incident est seulement consigné.
            |error| tracing::warn!(kind = ?error.kind(), "incident du micro"),
            None,
        )
        .map_err(|error| refused(&error))
}

/// Ne garde que la nature de l'erreur : son texte peut citer le nom du matériel.
fn refused(error: &cpal::Error) -> VoiceError {
    let kind = error.kind();
    tracing::warn!(?kind, "micro indisponible");
    match kind {
        ErrorKind::PermissionDenied => VoiceError::MicrophoneDenied,
        _ => VoiceError::Microphone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_windows_refusal_when_permission_denied() {
        // Act
        let error = refused(&ErrorKind::PermissionDenied.into());

        // Assert
        assert_eq!(error, VoiceError::MicrophoneDenied);
    }

    #[test]
    fn should_report_microphone_when_device_unplugged() {
        // Act
        let error = refused(&ErrorKind::DeviceNotAvailable.into());

        // Assert
        assert_eq!(error, VoiceError::Microphone);
    }
}
