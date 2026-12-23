//! Lecture d'une réponse à voix haute, phrase par phrase, pendant qu'elle arrive encore.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::error::VoiceError;
use crate::loudspeaker::Loudspeaker;
use crate::sound::Sound;
use crate::speech::{Script, spoken_parts};
use crate::synthesizer::Synthesizer;

/// Sortie du son.
pub(crate) trait Output {
    /// Met `sound` à la suite. N'attend que si trop de son est déjà en attente : une très longue
    /// réponse ne doit pas remplir la mémoire.
    fn play(&mut self, sound: &Sound) -> Result<(), VoiceError>;

    /// Attend la fin du son en attente.
    fn wait_end(&mut self) -> Result<(), VoiceError>;
}

enum Message {
    Text(String),
    End,
}

/// Lecture en cours. L'abandonner la fait taire sur-le-champ.
pub struct Reader {
    messages: Sender<Message>,
    silence: Arc<AtomicBool>,
}

impl Reader {
    /// Commence une lecture avec la voix `voice`. `load` rend le modèle, sur le fil de la lecture ;
    /// `ended` est appelé à la fin, sauf si la lecture a été abandonnée.
    pub fn start(
        load: impl FnOnce() -> Result<Arc<Synthesizer>, VoiceError> + Send + 'static,
        voice: u8,
        ended: impl FnOnce(Result<(), VoiceError>) + Send + 'static,
    ) -> Self {
        let (messages, received) = channel();
        let silence = Arc::new(AtomicBool::new(false));
        let quiet = Arc::clone(&silence);
        std::thread::spawn(move || {
            let result = load().and_then(|synthesizer| {
                read(
                    &received,
                    &quiet,
                    |text| synthesizer.say(text, voice, &quiet),
                    || Loudspeaker::open(Arc::clone(&quiet)),
                )
            });
            if !quiet.load(Ordering::Acquire) {
                ended(result);
            }
        });
        Self { messages, silence }
    }

    /// Ajoute la suite de la réponse.
    pub fn say(&self, delta: &str) {
        self.send(Message::Text(delta.to_owned()));
    }

    /// La réponse est complète : la lecture va à son terme.
    pub fn finish(&self) {
        self.send(Message::End);
    }

    fn send(&self, message: Message) {
        if self.messages.send(message).is_err() {
            tracing::debug!("texte reçu après la fin de la lecture");
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.silence.store(true, Ordering::Release);
    }
}

/// Dit chaque phrase dès qu'elle est complète ; le haut-parleur ne s'ouvre qu'à la première.
fn read<O: Output>(
    messages: &Receiver<Message>,
    silence: &AtomicBool,
    synthesize: impl Fn(&str) -> Result<Sound, VoiceError>,
    open: impl Fn() -> Result<O, VoiceError>,
) -> Result<(), VoiceError> {
    let mut script = Script::default();
    let mut output = None;
    // Le canal se ferme quand la lecture est abandonnée.
    while let Ok(message) = messages.recv() {
        let (sentences, last) = match message {
            Message::Text(delta) => (script.push(&delta), false),
            Message::End => (script.finish(), true),
        };
        for part in sentences.iter().flat_map(|sentence| spoken_parts(sentence)) {
            if silence.load(Ordering::Acquire) {
                return Ok(());
            }
            let sound = synthesize(&part)?;
            if silence.load(Ordering::Acquire) {
                return Ok(());
            }
            let output = match &mut output {
                Some(output) => output,
                empty => empty.insert(open()?),
            };
            output.play(&sound)?;
        }
        if last {
            break;
        }
    }
    output.map_or(Ok(()), |mut output| output.wait_end())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    struct Recorder<'a>(&'a RefCell<Vec<String>>);

    impl Output for Recorder<'_> {
        fn play(&mut self, sound: &Sound) -> Result<(), VoiceError> {
            let length = sound.samples().len();
            self.0.borrow_mut().push(format!("joué {length}"));
            Ok(())
        }

        fn wait_end(&mut self) -> Result<(), VoiceError> {
            self.0.borrow_mut().push("fin".to_owned());
            Ok(())
        }
    }

    /// Messages d'une réponse, canal refermé ensuite.
    fn answer(deltas: &[&str]) -> Receiver<Message> {
        let (sender, receiver) = channel();
        let texts = deltas.iter().map(|text| Message::Text((*text).to_owned()));
        texts
            .chain([Message::End])
            .for_each(|message| sender.send(message).expect("canal ouvert"));
        receiver
    }

    /// Étapes d'une lecture : ouverture, phrases dites et son joué.
    fn steps(deltas: &[&str], silent: bool) -> (Vec<String>, Result<(), VoiceError>) {
        let log = RefCell::new(Vec::new());
        let result = read(
            &answer(deltas),
            &AtomicBool::new(silent),
            |text| {
                log.borrow_mut().push(text.to_owned());
                let mut sound = Sound::new(1_000);
                sound.push([0.5, 0.5], 1);
                Ok(sound)
            },
            || {
                log.borrow_mut().push("ouvert".to_owned());
                Ok(Recorder(&log))
            },
        );
        (log.into_inner(), result)
    }

    #[test]
    fn should_play_each_sentence_in_order_when_answer_arrives() {
        // Act
        let (steps, result) = steps(&["Bonjour. Tout ", "va bien."], false);

        // Assert
        assert_eq!(result, Ok(()));
        assert_eq!(
            steps,
            [
                "Bonjour.",
                "ouvert",
                "joué 2",
                "Tout va bien.",
                "joué 2",
                "fin"
            ]
        );
    }

    #[test]
    fn should_keep_loudspeaker_closed_when_nothing_to_say() {
        // Act
        let (steps, result) = steps(&["```\ncode\n```"], false);

        // Assert
        assert_eq!((steps.len(), result), (0, Ok(())));
    }

    #[test]
    fn should_say_nothing_when_silenced_before_first_sentence() {
        // Act
        let (steps, result) = steps(&["Bonjour."], true);

        // Assert
        assert_eq!((steps.len(), result), (0, Ok(())));
    }

    #[test]
    fn should_cut_again_when_numbers_grow_in_words() {
        // Arrange
        let numbers = ["99"; 60].join(" ");

        // Act
        let (steps, _) = steps(&[&numbers], false);

        // Assert
        assert!(steps.len() > 6);
        assert!(steps.iter().all(|step| step.chars().count() <= 241));
    }

    #[test]
    fn should_keep_loudspeaker_closed_when_silenced_during_first_sentence() {
        // Arrange
        let log = RefCell::default();
        let silence = AtomicBool::new(false);

        // Act
        let result = read(
            &answer(&["Bonjour."]),
            &silence,
            |_| {
                silence.store(true, Ordering::Release);
                Ok(Sound::new(1_000))
            },
            || Ok(Recorder(&log)),
        );

        // Assert
        assert_eq!(result, Ok(()));
        assert!(log.borrow().is_empty());
    }

    #[test]
    fn should_stop_when_voice_fails() {
        // Arrange
        let log = RefCell::default();

        // Act
        let result = read(
            &answer(&["Bonjour."]),
            &AtomicBool::new(false),
            |_| Err(VoiceError::Synthesis),
            || Ok(Recorder(&log)),
        );

        // Assert
        assert_eq!(result, Err(VoiceError::Synthesis));
    }
}
