//! État du PIN dans le registre : hash et échecs consécutifs.

use jiff::Timestamp;
use nexus_core::{PinFailures, ProfileId, check_pin_format};
use rusqlite::{Connection, OptionalExtension, params};

use super::pin::{PinCheck, UnlockedProfile};
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;
use crate::pin_hash::pin_matches;

/// État du PIN tel qu'il est stocké.
pub(super) struct PinState {
    pub(super) hash: Option<String>,
    pub(super) failures: Option<PinFailures>,
}

pub(super) fn read_pin_state(
    connection: &Connection,
    id: &ProfileId,
) -> Result<PinState, StorageError> {
    let (hash, count, last_ms) = connection
        .query_row(
            "SELECT pin_hash, pin_failures, pin_last_failure_ms FROM profiles WHERE id = ?1",
            [id.as_str()],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            },
        )
        .optional()?
        .ok_or(StorageError::ProfileNotFound)?;
    let failures = match last_ms {
        None => None,
        Some(last_ms) => Some(PinFailures {
            consecutive: u32::try_from(count).map_err(|_| StorageError::CorruptValue)?,
            last: from_millis(last_ms)?,
        }),
    };
    Ok(PinState { hash, failures })
}

/// Ramène à `now` un dernier échec daté du futur, après une horloge avancée puis remise à
/// l'heure : le délai repart de maintenant au lieu de bloquer jusqu'à cette date.
pub(super) fn clamp_to_now(
    connection: &Connection,
    id: &ProfileId,
    failures: Option<PinFailures>,
    now: Timestamp,
) -> Result<Option<PinFailures>, StorageError> {
    let clamped = failures.map(|failures| PinFailures {
        last: failures.last.min(now),
        ..failures
    });
    if clamped != failures {
        write_failures(connection, id, clamped)?;
    }
    Ok(clamped)
}

/// Compare le PIN et met à jour les échecs ; un PIN mal formé échoue sans hachage.
pub(super) fn attempt(
    connection: &Connection,
    id: &ProfileId,
    pin: &str,
    hash: &str,
    failures: Option<PinFailures>,
    now: Timestamp,
) -> Result<PinCheck, StorageError> {
    if check_pin_format(pin).is_ok() && pin_matches(pin, hash)? {
        write_failures(connection, id, None)?;
        Ok(PinCheck::Unlocked(UnlockedProfile::new(id.clone())))
    } else {
        write_failures(connection, id, Some(next_failure(failures, now)))?;
        Ok(PinCheck::Rejected)
    }
}

fn next_failure(previous: Option<PinFailures>, now: Timestamp) -> PinFailures {
    PinFailures {
        consecutive: previous.map_or(1, |failures| failures.consecutive.saturating_add(1)),
        last: now,
    }
}

fn write_failures(
    connection: &Connection,
    id: &ProfileId,
    failures: Option<PinFailures>,
) -> Result<(), StorageError> {
    let count = failures.map_or(0, |failures| i64::from(failures.consecutive));
    let last_ms = failures.map(|failures| to_millis(failures.last));
    connection.execute(
        "UPDATE profiles SET pin_failures = ?2, pin_last_failure_ms = ?3 WHERE id = ?1",
        params![id.as_str(), count, last_ms],
    )?;
    Ok(())
}
