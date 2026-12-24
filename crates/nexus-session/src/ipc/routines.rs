//! Routines du profil (ADR-0025).

use jiff::Timestamp;
use nexus_core::{MicroUsd, RoutineSchedule};
use nexus_storage::{Routine, RoutineDraft};
use serde::{Deserialize, Serialize};

use crate::error::SessionError;
use crate::scheduler::LATE_AFTER;

/// Longueur maximale de la demande.
const MAX_CHARS: usize = 500;
/// Une seule requête coûte déjà près de 0,05 $.
const MIN_CAP_MICROS: u64 = 50_000;
const MAX_CAP_MICROS: u64 = 1_000_000;

/// Routine saisie. Elle cite un texte de l'utilisateur : pas de `Debug`.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineInput {
    pub text: String,
    /// Un bit par jour, lundi au bit 0.
    pub days: u8,
    /// Minute du jour, à Paris.
    pub minute: u16,
    pub cap_micros: u64,
}

impl RoutineInput {
    /// Routine à enregistrer.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidRoutine`] si une valeur est hors bornes.
    pub(crate) fn validated(&self) -> Result<RoutineDraft, SessionError> {
        let text = self.text.trim();
        let is_valid = !text.is_empty()
            && text.chars().count() <= MAX_CHARS
            && (MIN_CAP_MICROS..=MAX_CAP_MICROS).contains(&self.cap_micros);
        let schedule = RoutineSchedule::new(self.days, self.minute).filter(|_| is_valid);
        Ok(RoutineDraft {
            text: text.to_owned(),
            schedule: schedule.ok_or(SessionError::InvalidRoutine)?,
            cap: MicroUsd::from_micros(self.cap_micros),
        })
    }
}

/// Échéance passée d'une routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PendingRoutine {
    /// C'est l'heure : l'interface la lance.
    Due,
    /// Le profil était fermé, ou NEXUS éteint : l'utilisateur décide.
    Missed,
}

/// Routine telle que l'interface la montre.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineDto {
    pub id: i64,
    pub text: String,
    pub days: u8,
    pub minute: u16,
    pub cap_micros: u64,
    pub active: bool,
    pub pending: Option<PendingRoutine>,
}

impl RoutineDto {
    pub(crate) fn at(routine: Routine, now: Timestamp) -> Self {
        let pending = routine.pending(now).map(|due_at| {
            if now.duration_since(due_at) > LATE_AFTER {
                PendingRoutine::Missed
            } else {
                PendingRoutine::Due
            }
        });
        Self {
            id: routine.id.as_i64(),
            days: routine.draft.schedule.days(),
            minute: routine.draft.schedule.minute(),
            cap_micros: routine.draft.cap.as_micros(),
            active: routine.is_active,
            pending,
            text: routine.draft.text,
        }
    }
}
