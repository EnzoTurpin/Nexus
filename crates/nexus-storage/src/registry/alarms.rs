//! Index des rappels (ADR-0016, D4 et D6) : profil, identifiant du rappel, instant et état de la
//! sonnerie, jamais le texte. La base du profil fait foi ; la session recopie ici ses rappels en
//! attente, et reprend à l'ouverture du profil ce que l'ordonnanceur a noté en son absence.

use jiff::Timestamp;
use nexus_core::ProfileId;
use rusqlite::{Row, TransactionBehavior, params};

use super::ProfileRegistry;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;
use crate::profile_store::ReminderId;

/// État d'une sonnerie dans l'index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmState {
    /// Pas encore sonné.
    Pending,
    /// L'ordonnanceur appelle Windows ; l'issue n'est pas encore connue.
    Firing,
    /// La notification est partie.
    Notified,
    /// L'échéance était trop ancienne pour notifier.
    Missed,
    /// Windows a refusé la notification.
    Failed,
}

impl AlarmState {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Firing => "firing",
            Self::Notified => "notified",
            Self::Missed => "missed",
            Self::Failed => "failed",
        }
    }

    fn parse(text: &str) -> Result<Self, StorageError> {
        match text {
            "pending" => Ok(Self::Pending),
            "firing" => Ok(Self::Firing),
            "notified" => Ok(Self::Notified),
            "missed" => Ok(Self::Missed),
            "failed" => Ok(Self::Failed),
            _ => Err(StorageError::CorruptValue),
        }
    }
}

/// Entrée de l'index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    pub profile: ProfileId,
    pub reminder: ReminderId,
    pub due_at: Timestamp,
    pub state: AlarmState,
    /// Instant où l'issue a été notée.
    pub settled_at: Option<Timestamp>,
}

const ALARM_COLUMNS: &str = "profile_id, reminder_id, due_at_ms, state, settled_at_ms";

fn alarm_from_row(row: &Row<'_>) -> Result<Alarm, StorageError> {
    let profile: String = row.get(0)?;
    let state: String = row.get(3)?;
    let settled_ms: Option<i64> = row.get(4)?;
    Ok(Alarm {
        profile: profile.parse().map_err(|_| StorageError::CorruptValue)?,
        reminder: ReminderId::from_raw(row.get(1)?),
        due_at: from_millis(row.get(2)?)?,
        state: AlarmState::parse(&state)?,
        settled_at: settled_ms.map(from_millis).transpose()?,
    })
}

impl ProfileRegistry {
    /// Remplace les sonneries en attente du profil par `alarms`. Les sonneries déjà notées
    /// restent, jusqu'à ce que la session les reprenne.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas, [`StorageError::Sqlite`] si
    /// la base échoue.
    pub fn replace_alarms(
        &mut self,
        profile: &ProfileId,
        alarms: &[(ReminderId, Timestamp)],
    ) -> Result<(), StorageError> {
        self.get(profile)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "DELETE FROM reminder_alarms WHERE profile_id = ?1 AND state = 'pending'",
            [profile.as_str()],
        )?;
        {
            let mut insert = transaction.prepare(
                "INSERT INTO reminder_alarms (profile_id, reminder_id, due_at_ms) \
                 VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
            )?;
            for (reminder, due_at) in alarms {
                insert.execute(params![
                    profile.as_str(),
                    reminder.as_i64(),
                    to_millis(*due_at)
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Au plus `limit` sonneries en attente dont l'instant est atteint, la plus ancienne d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn due_alarms(&self, now: Timestamp, limit: u32) -> Result<Vec<Alarm>, StorageError> {
        let sql = format!(
            "SELECT {ALARM_COLUMNS} FROM reminder_alarms \
             WHERE state = 'pending' AND due_at_ms <= ?1 ORDER BY due_at_ms LIMIT ?2"
        );
        self.alarms_where(&sql, params![to_millis(now), i64::from(limit)])
    }

    /// Instant de la prochaine sonnerie en attente.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn next_alarm(&self) -> Result<Option<Timestamp>, StorageError> {
        let due_ms: Option<i64> = self.connection.query_row(
            "SELECT min(due_at_ms) FROM reminder_alarms WHERE state = 'pending'",
            [],
            |row| row.get(0),
        )?;
        due_ms.map(from_millis).transpose()
    }

    /// Fait passer la sonnerie de `from` à `to`. Rend faux si elle n'était plus dans l'état
    /// `from` : quelqu'un d'autre l'a traitée.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn move_alarm(
        &mut self,
        alarm: &Alarm,
        from: AlarmState,
        to: AlarmState,
        now: Timestamp,
    ) -> Result<bool, StorageError> {
        let settled_ms = (to != AlarmState::Firing).then(|| to_millis(now));
        let changed = self.connection.execute(
            "UPDATE reminder_alarms SET state = ?4, settled_at_ms = ?5 \
             WHERE profile_id = ?1 AND reminder_id = ?2 AND state = ?3",
            params![
                alarm.profile.as_str(),
                alarm.reminder.as_i64(),
                from.as_str(),
                to.as_str(),
                settled_ms
            ],
        )?;
        Ok(changed > 0)
    }

    /// Note en échec les sonneries restées « en cours » d'une exécution précédente, et rend leurs
    /// profils, chacun une fois.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn fail_interrupted_alarms(
        &mut self,
        now: Timestamp,
    ) -> Result<Vec<ProfileId>, StorageError> {
        let sql = format!("SELECT {ALARM_COLUMNS} FROM reminder_alarms WHERE state = 'firing'");
        let interrupted = self.alarms_where(&sql, [])?;
        let mut profiles = Vec::new();
        for alarm in interrupted {
            self.move_alarm(&alarm, AlarmState::Firing, AlarmState::Failed, now)?;
            if !profiles.contains(&alarm.profile) {
                profiles.push(alarm.profile);
            }
        }
        Ok(profiles)
    }

    /// Oublie toutes les échéances du profil, même sonnées ou manquées : sa base restaurée numérote
    /// peut-être d'autres rappels.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn forget_alarms(&mut self, profile: &ProfileId) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM reminder_alarms WHERE profile_id = ?1",
            [profile.as_str()],
        )?;
        Ok(())
    }

    /// Retire la sonnerie de l'index, quel que soit son état.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn remove_alarm(&mut self, alarm: &Alarm) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM reminder_alarms WHERE profile_id = ?1 AND reminder_id = ?2",
            params![alarm.profile.as_str(), alarm.reminder.as_i64()],
        )?;
        Ok(())
    }

    /// Sonneries du profil qui ne sont plus en attente : ce que la session doit reprendre dans la
    /// base du profil.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn settled_alarms(&self, profile: &ProfileId) -> Result<Vec<Alarm>, StorageError> {
        let sql = format!(
            "SELECT {ALARM_COLUMNS} FROM reminder_alarms \
             WHERE profile_id = ?1 AND state <> 'pending' ORDER BY due_at_ms"
        );
        self.alarms_where(&sql, params![profile.as_str()])
    }

    /// Nombre de rappels de `profile` notés manqués ou refusés par Windows, pas encore reportés dans
    /// sa base.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn missed_count(&self, profile: &ProfileId) -> Result<u32, StorageError> {
        Ok(self.connection.query_row(
            "SELECT count(*) FROM reminder_alarms \
             WHERE profile_id = ?1 AND state IN ('missed', 'failed')",
            [profile.as_str()],
            |row| row.get(0),
        )?)
    }

    /// Sonneries du profil, toutes états confondus, la plus proche d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn alarms_of(&self, profile: &ProfileId) -> Result<Vec<Alarm>, StorageError> {
        let sql = format!(
            "SELECT {ALARM_COLUMNS} FROM reminder_alarms WHERE profile_id = ?1 \
             ORDER BY due_at_ms, reminder_id"
        );
        self.alarms_where(&sql, params![profile.as_str()])
    }

    fn alarms_where(
        &self,
        sql: &str,
        parameters: impl rusqlite::Params,
    ) -> Result<Vec<Alarm>, StorageError> {
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map(parameters, |row| Ok(alarm_from_row(row)))?;
        rows.map(|row| row?).collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;
    use crate::registry::tests::{melvyn, registry_with};

    fn at(hours: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(hours)
    }

    fn reminder(raw: i64) -> ReminderId {
        ReminderId::from_raw(raw)
    }

    /// Registre de Melvyn avec deux sonneries en attente, à 1 h et à 2 h.
    fn registry() -> ProfileRegistry {
        let mut registry = registry_with("melvyn");
        registry
            .replace_alarms(&melvyn(), &[(reminder(1), at(1)), (reminder(2), at(2))])
            .expect("index écrit");
        registry
    }

    fn ids(alarms: &[Alarm]) -> Vec<i64> {
        alarms.iter().map(|alarm| alarm.reminder.as_i64()).collect()
    }

    #[test]
    fn should_replace_pending_alarms_when_profile_synced_again() {
        // Arrange
        let mut registry = registry();

        // Act
        registry
            .replace_alarms(&melvyn(), &[(reminder(2), at(2))])
            .expect("index réécrit");

        // Assert
        assert_eq!(ids(&registry.alarms_of(&melvyn()).expect("index lu")), [2]);
    }

    #[test]
    fn should_keep_settled_alarm_when_profile_synced_again() {
        // Arrange
        let mut registry = registry();
        let first = registry.due_alarms(at(1), 5).expect("lues").remove(0);
        registry
            .move_alarm(&first, AlarmState::Pending, AlarmState::Notified, at(1))
            .expect("notée");

        // Act
        registry
            .replace_alarms(&melvyn(), &[(reminder(1), at(1))])
            .expect("index réécrit");

        // Assert
        let settled = registry.settled_alarms(&melvyn()).expect("lues");
        assert_eq!(
            settled.iter().map(|alarm| alarm.state).collect::<Vec<_>>(),
            [AlarmState::Notified]
        );
    }

    #[test]
    fn should_refuse_alarms_when_profile_unknown() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.replace_alarms(&melvyn(), &[(reminder(1), at(1))]);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }

    #[test]
    fn should_give_only_reached_alarms_when_due_alarms_read() {
        // Arrange
        let registry = registry();

        // Act
        let due = registry.due_alarms(at(1), 5).expect("lues");

        // Assert
        assert_eq!(ids(&due), [1]);
    }

    #[test]
    fn should_give_earliest_pending_instant_when_next_alarm_read() {
        // Arrange
        let registry = registry();

        // Act
        let next = registry.next_alarm().expect("lue");

        // Assert
        assert_eq!(next, Some(at(1)));
    }

    #[test]
    fn should_refuse_move_when_alarm_already_taken() {
        // Arrange
        let mut registry = registry();
        let first = registry.due_alarms(at(1), 5).expect("lues").remove(0);
        registry
            .move_alarm(&first, AlarmState::Pending, AlarmState::Firing, at(1))
            .expect("prise");

        // Act
        let moved = registry
            .move_alarm(&first, AlarmState::Pending, AlarmState::Firing, at(1))
            .expect("tentée");

        // Assert
        assert!(!moved);
    }

    #[test]
    fn should_forget_alarm_when_removed() {
        // Arrange
        let mut registry = registry();
        let first = registry.due_alarms(at(1), 5).expect("lues").remove(0);

        // Act
        registry.remove_alarm(&first).expect("retirée");

        // Assert
        assert_eq!(ids(&registry.alarms_of(&melvyn()).expect("index lu")), [2]);
    }
}
