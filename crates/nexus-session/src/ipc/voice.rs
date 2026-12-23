//! Voix, côté interface (ADR-0020). Le texte entendu ne s'affiche pas en `Debug`.

use serde::Serialize;

use super::IpcErrorCode;

/// État de la voix pour le profil ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatusDto {
    /// Le profil a activé la voix.
    pub enabled: bool,
    /// Les modèles sont sur le PC.
    pub installed: bool,
    /// Le raccourci clavier répond ; faux aussi quand la voix n'est pas prête.
    pub shortcut: bool,
    /// Lecture des réponses.
    pub speech: SpeechStatusDto,
    /// Appel « Nexus ».
    pub wake: WakeStatusDto,
    /// Taille des modèles, en octets.
    pub total_bytes: u64,
    /// Octets des modèles qui manquent.
    pub missing_bytes: u64,
    /// Octets déjà là pendant un téléchargement.
    pub received_bytes: Option<u64>,
    /// Raison de l'échec du dernier téléchargement.
    pub failure: Option<IpcErrorCode>,
}

/// Lecture des réponses à voix haute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechStatusDto {
    /// NEXUS lit ses réponses aux messages dictés.
    pub enabled: bool,
    /// Voix choisie, à partir de zéro.
    pub voice: u8,
    /// Les modèles de la parole sont sur le PC.
    pub installed: bool,
}

/// Appel « Nexus » à la voix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeStatusDto {
    /// Le profil l'a activé.
    pub enabled: bool,
    /// Son détecteur de parole est sur le PC.
    pub installed: bool,
}

/// Micro de l'appel « Nexus ».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WakeStateDto {
    /// Fermé : appel coupé, écoute au bouton ou réponse en cours, ou Windows verrouillé.
    #[default]
    Off,
    /// Ouvert, en attente de « Nexus ».
    Listening,
    /// Ouvert, en attente de la demande : « Nexus » vient d'être dit.
    Attentive,
    /// Fermé jusqu'à ce que l'utilisateur le rouvre.
    Paused,
}

/// Pourquoi une écoute finit sans texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceStopReason {
    /// Relâché avant que le micro ne s'ouvre.
    TooShort,
    /// Aucune parole reconnue.
    NothingHeard,
    /// Annulée par l'utilisateur, l'arrêt d'urgence ou la coupure de la voix.
    Cancelled,
}

/// Étape d'une écoute ou d'une lecture.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VoiceEventDto {
    /// Le micro s'ouvre : il ne capte pas encore.
    Opening,
    /// Le micro capte.
    Listening,
    /// Le micro est fermé, NEXUS écrit ce qu'il a entendu.
    Writing,
    /// Texte entendu, à envoyer comme un message écrit ; `cut_short` : coupé par la durée maximale,
    /// il attend que l'utilisateur l'envoie.
    Heard { text: String, cut_short: bool },
    /// Fin sans texte.
    Stopped { reason: VoiceStopReason },
    /// Échec de l'écoute.
    Failed { code: IpcErrorCode },
    /// NEXUS commence ou finit de lire ; une écoute peut suivre son cours.
    Speaking { active: bool },
    /// Le micro de l'appel « Nexus » s'ouvre ou se ferme.
    Waking { state: WakeStateDto },
    /// Échec de la lecture.
    SpeechFailed { code: IpcErrorCode },
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn should_tag_events_by_kind_when_sent() {
        // Arrange
        let events = [
            VoiceEventDto::Listening,
            VoiceEventDto::Heard {
                text: "bonjour".to_owned(),
                cut_short: false,
            },
            VoiceEventDto::Stopped {
                reason: VoiceStopReason::NothingHeard,
            },
            VoiceEventDto::Failed {
                code: IpcErrorCode::MicrophoneDenied,
            },
            VoiceEventDto::Speaking { active: true },
            VoiceEventDto::Waking {
                state: WakeStateDto::Attentive,
            },
            VoiceEventDto::SpeechFailed {
                code: IpcErrorCode::LoudspeakerUnavailable,
            },
        ];

        // Act
        let sent = serde_json::to_value(events).expect("événements sérialisés");

        // Assert
        assert_eq!(
            sent,
            json!([
                { "kind": "listening" },
                { "kind": "heard", "text": "bonjour", "cutShort": false },
                { "kind": "stopped", "reason": "nothingHeard" },
                { "kind": "failed", "code": "MICROPHONE_DENIED" },
                { "kind": "speaking", "active": true },
                { "kind": "waking", "state": "attentive" },
                { "kind": "speechFailed", "code": "LOUDSPEAKER_UNAVAILABLE" }
            ])
        );
    }
}
