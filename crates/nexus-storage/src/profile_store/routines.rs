//! Routines du profil (ADR-0025) : une demande, un horaire et un plafond de dépense.

use std::fmt;

use jiff::Timestamp;
use nexus_core::{MicroUsd, RoutineSchedule};
use rusqlite::{OptionalExtension, Row, params};

use super::ProfileStore;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;
use crate::registry::UnlockedProfile;

/// Identifiant d'une routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutineId(i64);

impl RoutineId {
    /// Identifiant tel que l'interface le renvoie.
    #[must_use]
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// Valeur brute de l'identifiant.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// Ce que l'utilisateur écrit d'une routine.
#[derive(Clone, PartialEq, Eq)]
pub struct RoutineDraft {
    pub text: String,
    pub schedule: RoutineSchedule,
    pub cap: MicroUsd,
}

impl fmt::Debug for RoutineDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RoutineDraft")
            .field("schedule", &self.schedule)
            .field("cap", &self.cap)
            .finish_non_exhaustive()
    }
}

/// Routine relue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Routine {
    pub id: RoutineId,
    pub draft: RoutineDraft,
    pub is_active: bool,
    handled_until: Timestamp,
}

impl Routine {
    /// Échéance passée qui n'a été ni faite ni écartée ; aucune pour une routine suspendue.
    #[must_use]
    pub fn pending(&self, now: Timestamp) -> Option<Timestamp> {
        let last = self.draft.schedule.last_until(now)?;
        (self.is_active && last > self.handled_until).then_some(last)
    }
}

const COLUMNS: &str = "id, text, days, minute, cap_micros, active, handled_until_ms";

fn from_row(row: &Row<'_>) -> Result<Routine, StorageError> {
    let schedule = RoutineSchedule::new(row.get(2)?, row.get(3)?);
    let cap: i64 = row.get(4)?;
    Ok(Routine {
        id: RoutineId(row.get(0)?),
        draft: RoutineDraft {
            text: row.get(1)?,
            schedule: schedule.ok_or(StorageError::CorruptValue)?,
            cap: MicroUsd::from_micros(u64::try_from(cap).map_err(|_| StorageError::CorruptValue)?),
        },
        is_active: row.get(5)?,
        handled_until: from_millis(row.get(6)?)?,
    })
}

impl ProfileStore {
    /// Routines du profil, de la plus tôt à la plus tard dans la journée.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue, [`StorageError::CorruptValue`] sur une valeur
    /// illisible.
    pub fn routines(&self) -> Result<Vec<Routine>, StorageError> {
        let sql = format!("SELECT {COLUMNS} FROM routines ORDER BY minute, id");
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map([], |row| Ok(from_row(row)))?;
        rows.map(|row| row?).collect()
    }

    /// Ajoute une routine : elle dépensera sans demander, le PIN de `proof` est donc exigé. Sa
    /// première échéance vient après `now`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil,
    /// [`StorageError::Sqlite`] si une valeur est hors bornes ou si SQLite échoue.
    pub fn add_routine(
        &mut self,
        proof: &UnlockedProfile,
        draft: &RoutineDraft,
        now: Timestamp,
    ) -> Result<RoutineId, StorageError> {
        self.check_owner(proof)?;
        let cap = i64::try_from(draft.cap.as_micros()).map_err(|_| StorageError::OutOfRange)?;
        self.connection.execute(
            "INSERT INTO routines (text, days, minute, cap_micros, handled_until_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                draft.text,
                draft.schedule.days(),
                draft.schedule.minute(),
                cap,
                to_millis(now)
            ],
        )?;
        Ok(RoutineId(self.connection.last_insert_rowid()))
    }

    /// Suspend ou reprend une routine. Reprise, elle ne rattrape pas ce qui s'est passé avant.
    ///
    /// # Errors
    ///
    /// [`StorageError::RoutineNotFound`] si elle n'existe pas.
    pub fn set_routine_active(
        &mut self,
        id: RoutineId,
        is_active: bool,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE routines SET active = ?2, handled_until_ms = ?3 WHERE id = ?1",
            params![id.0, is_active, to_millis(now)],
        )?;
        ensure_found(changed)
    }

    /// Supprime une routine.
    ///
    /// # Errors
    ///
    /// [`StorageError::RoutineNotFound`] si elle n'existe pas.
    pub fn delete_routine(&mut self, id: RoutineId) -> Result<(), StorageError> {
        let changed = self
            .connection
            .execute("DELETE FROM routines WHERE id = ?1", [id.0])?;
        ensure_found(changed)
    }

    /// Prend l'échéance passée de la routine `id`, pour l'exécuter ou l'écarter : une seconde
    /// demande n'en trouve plus. Rend rien si aucune n'est passée.
    ///
    /// # Errors
    ///
    /// [`StorageError::RoutineNotFound`] si elle n'existe pas.
    pub fn claim_routine(
        &mut self,
        id: RoutineId,
        now: Timestamp,
    ) -> Result<Option<RoutineDraft>, StorageError> {
        let sql = format!("SELECT {COLUMNS} FROM routines WHERE id = ?1");
        let routine = self
            .connection
            .query_row(&sql, [id.0], |row| Ok(from_row(row)))
            .optional()?
            .ok_or(StorageError::RoutineNotFound)??;
        if routine.pending(now).is_none() {
            return Ok(None);
        }
        self.connection.execute(
            "UPDATE routines SET handled_until_ms = ?2 WHERE id = ?1",
            params![id.0, to_millis(now)],
        )?;
        Ok(Some(routine.draft))
    }
}

const fn ensure_found(changed: usize) -> Result<(), StorageError> {
    if changed == 0 {
        Err(StorageError::RoutineNotFound)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use nexus_core::{Profile, ProfileId};
    use tempfile::TempDir;

    use super::*;
    use crate::{PinCheck, ProfileRegistry};

    /// Jeudi 24 décembre 2026, 8 h à Paris.
    fn eight() -> Timestamp {
        "2026-12-24T07:00:00Z".parse().expect("instant valide")
    }

    fn hours(count: i64) -> SignedDuration {
        SignedDuration::from_hours(count)
    }

    fn unlocked(dir: &TempDir, name: &str) -> UnlockedProfile {
        let mut registry = ProfileRegistry::open(dir.path()).expect("registre");
        let id: ProfileId = name.parse().expect("identifiant");
        let profile = Profile::new(id.clone(), name.parse().expect("nom"));
        registry.create(&profile, eight()).expect("profil créé");
        match registry.verify_pin(&id, "", eight()).expect("vérifié") {
            PinCheck::Unlocked(unlocked) => unlocked,
            _ => panic!("profil sans PIN"),
        }
    }

    fn draft() -> RoutineDraft {
        RoutineDraft {
            text: "Résume ma journée".to_owned(),
            schedule: RoutineSchedule::new(127, 8 * 60).expect("horaire valide"),
            cap: MicroUsd::from_micros(150_000),
        }
    }

    /// Base dont la routine de 8 h a été créée la veille à midi.
    fn store_with_routine() -> (TempDir, ProfileStore, RoutineId) {
        let dir = TempDir::new().expect("dossier temporaire");
        let proof = unlocked(&dir, "melvyn");
        let mut store = ProfileStore::open(dir.path(), &proof).expect("base ouverte");
        let id = store
            .add_routine(&proof, &draft(), eight() - hours(20))
            .expect("routine ajoutée");
        (dir, store, id)
    }

    #[test]
    fn should_claim_routine_once_when_its_time_has_come() {
        // Arrange
        let (_dir, mut store, id) = store_with_routine();

        // Act
        let claims = [
            store.claim_routine(id, eight()).expect("prise"),
            store.claim_routine(id, eight()).expect("prise"),
        ];

        // Assert
        assert_eq!(claims, [Some(draft()), None]);
    }

    #[test]
    fn should_not_claim_routine_when_its_time_is_to_come() {
        // Arrange
        let (_dir, mut store, id) = store_with_routine();

        // Act
        let claimed = store.claim_routine(id, eight() - hours(1));

        // Assert
        assert_eq!(claimed.expect("lue"), None);
    }

    #[test]
    fn should_not_catch_up_when_routine_resumes() {
        // Arrange
        let (_dir, mut store, id) = store_with_routine();
        store
            .set_routine_active(id, false, eight() - hours(1))
            .expect("suspendue");

        // Act
        store
            .set_routine_active(id, true, eight() + hours(1))
            .expect("reprise");

        // Assert
        let routine = store.routines().expect("lues").remove(0);
        assert_eq!(routine.pending(eight() + hours(2)), None);
    }

    #[test]
    fn should_have_nothing_pending_when_suspended() {
        // Arrange
        let (_dir, mut store, id) = store_with_routine();
        store
            .set_routine_active(id, false, eight() - hours(1))
            .expect("suspendue");

        // Act
        let pending = store.routines().expect("lues").remove(0).pending(eight());

        // Assert
        assert_eq!(pending, None);
    }

    #[test]
    fn should_refuse_routine_when_proof_is_of_another_profile() {
        // Arrange
        let (dir, mut store, _id) = store_with_routine();
        let other = unlocked(&dir, "maman");

        // Act
        let added = store.add_routine(&other, &draft(), eight());

        // Assert
        assert!(matches!(added, Err(StorageError::ProfileMismatch)));
    }

    #[test]
    fn should_say_not_found_when_routine_was_deleted() {
        // Arrange
        let (_dir, mut store, id) = store_with_routine();
        store.delete_routine(id).expect("supprimée");

        // Act
        let again = store.delete_routine(id);

        // Assert
        assert!(matches!(again, Err(StorageError::RoutineNotFound)));
    }
}
