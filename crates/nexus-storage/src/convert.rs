//! Conversions entre les types du cœur et les entiers SQLite.
//!
//! SQLite ne stocke que des `i64` signés : chaque passage depuis un `u64` est vérifié, et une
//! valeur relue hors de son domaine est signalée comme corrompue.

use jiff::Timestamp;
use nexus_core::MicroUsd;

use crate::error::StorageError;

/// Instant en millisecondes UTC, tel qu'il est stocké.
pub(crate) fn to_millis(instant: Timestamp) -> i64 {
    instant.as_millisecond()
}

/// Instant relu ; une valeur hors du calendrier est corrompue.
pub(crate) fn from_millis(stored: i64) -> Result<Timestamp, StorageError> {
    Timestamp::from_millisecond(stored).map_err(|_| StorageError::CorruptValue)
}

/// Compteur à stocker ; refusé s'il dépasse `i64::MAX`.
pub(crate) fn to_i64(count: u64) -> Result<i64, StorageError> {
    i64::try_from(count).map_err(|_| StorageError::OutOfRange)
}

/// Montant à stocker ; refusé s'il dépasse `i64::MAX`.
pub(crate) fn micro_usd_to_i64(amount: MicroUsd) -> Result<i64, StorageError> {
    i64::try_from(amount.as_micros()).map_err(|_| StorageError::OutOfRange)
}

/// Montant relu ; un montant négatif est corrompu.
pub(crate) fn micro_usd_from_i64(stored: i64) -> Result<MicroUsd, StorageError> {
    u64::try_from(stored)
        .map(MicroUsd::from_micros)
        .map_err(|_| StorageError::CorruptValue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_store_millis_when_converting_timestamp() {
        // Arrange
        let instant: Timestamp = "2026-12-17T10:00:00.250Z".parse().expect("instant valide");

        // Act
        let millis = to_millis(instant);

        // Assert
        assert_eq!(millis, 1_797_501_600_250);
    }

    #[test]
    fn should_round_trip_timestamp_when_stored_as_millis() {
        // Arrange
        let instant: Timestamp = "2026-12-17T10:00:00.250Z".parse().expect("instant valide");

        // Act
        let restored = from_millis(to_millis(instant)).expect("instant relu");

        // Assert
        assert_eq!(restored, instant);
    }

    #[test]
    fn should_reject_stored_millis_when_out_of_range() {
        // Arrange
        let stored = i64::MAX;

        // Act
        let instant = from_millis(stored);

        // Assert
        assert!(matches!(instant, Err(StorageError::CorruptValue)));
    }

    #[test]
    fn should_convert_micro_usd_when_within_i64() {
        // Arrange
        let amount = MicroUsd::from_whole_dollars(20);

        // Act
        let stored = micro_usd_to_i64(amount).expect("montant représentable");

        // Assert
        assert_eq!(micro_usd_from_i64(stored).expect("montant relu"), amount);
    }

    #[test]
    fn should_reject_micro_usd_when_above_i64_max() {
        // Arrange
        let amount = MicroUsd::from_micros(u64::MAX);

        // Act
        let stored = micro_usd_to_i64(amount);

        // Assert
        assert!(matches!(stored, Err(StorageError::OutOfRange)));
    }

    #[test]
    fn should_reject_stored_amount_when_negative() {
        // Arrange
        let stored = -1;

        // Act
        let amount = micro_usd_from_i64(stored);

        // Assert
        assert!(matches!(amount, Err(StorageError::CorruptValue)));
    }

    #[test]
    fn should_reject_token_count_when_above_i64_max() {
        // Arrange
        let count = u64::MAX;

        // Act
        let stored = to_i64(count);

        // Assert
        assert!(matches!(stored, Err(StorageError::OutOfRange)));
    }
}
