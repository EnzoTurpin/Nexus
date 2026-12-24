//! Consommation de l'API et alertes de budget (ADR-0012), en ajout seul.
//!
//! Le mois de facturation est calculé ici, à l'heure de Paris, à partir de l'instant fourni :
//! l'appelant ne peut pas le contredire.

use jiff::Timestamp;
use nexus_core::{BillingMonth, MicroUsd};
use rusqlite::params;

use super::ProfileStore;
use crate::convert::{micro_usd_from_i64, micro_usd_to_i64, to_i64, to_millis};
use crate::error::StorageError;

/// Consommation d'une requête, lue dans le champ `usage` de la réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRecord {
    pub model: String,
    pub input_tokens: u64,
    pub cache_write_tokens: u64,
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub cost: MicroUsd,
}

impl ProfileStore {
    /// Enregistre la consommation d'une requête.
    ///
    /// # Errors
    ///
    /// [`StorageError::OutOfRange`] si un compteur dépasse ce que SQLite stocke.
    pub fn record_usage(
        &mut self,
        usage: &UsageRecord,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO usage (at_ms, billing_month, model, input_tokens, cache_write_tokens, \
             cache_read_tokens, output_tokens, cost_micros) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                to_millis(now),
                BillingMonth::containing(now).as_key(),
                usage.model,
                to_i64(usage.input_tokens)?,
                to_i64(usage.cache_write_tokens)?,
                to_i64(usage.cache_read_tokens)?,
                to_i64(usage.output_tokens)?,
                micro_usd_to_i64(usage.cost)?,
            ],
        )?;
        Ok(())
    }

    /// Dépense totale d'un mois de facturation.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la somme déborde ou si SQLite échoue.
    pub fn monthly_spend(&self, month: BillingMonth) -> Result<MicroUsd, StorageError> {
        let total = self.connection.query_row(
            "SELECT coalesce(sum(cost_micros), 0) FROM usage WHERE billing_month = ?1",
            [month.as_key()],
            |row| row.get(0),
        )?;
        micro_usd_from_i64(total)
    }

    /// Repère de la dernière dépense enregistrée, pour [`Self::spend_since`].
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn usage_mark(&self) -> Result<i64, StorageError> {
        let sql = "SELECT coalesce(max(id), 0) FROM usage";
        Ok(self.connection.query_row(sql, [], |row| row.get(0))?)
    }

    /// Dépense enregistrée depuis le repère `mark`. L'ordre d'écriture compte, pas l'heure : une
    /// horloge qui recule ne cache rien.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn spend_since(&self, mark: i64) -> Result<MicroUsd, StorageError> {
        let total = self.connection.query_row(
            "SELECT coalesce(sum(cost_micros), 0) FROM usage WHERE id > ?1",
            [mark],
            |row| row.get(0),
        )?;
        micro_usd_from_i64(total)
    }

    /// Réserve l'alerte des 80 % du mois de `now` : `true` au premier appel du mois seulement.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn claim_budget_alert(&mut self, now: Timestamp) -> Result<bool, StorageError> {
        let inserted = self.connection.execute(
            "INSERT OR IGNORE INTO budget_alerts (billing_month, sent_at_ms) VALUES (?1, ?2)",
            params![BillingMonth::containing(now).as_key(), to_millis(now)],
        )?;
        Ok(inserted == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(instant: &str) -> Timestamp {
        instant.parse().expect("instant valide")
    }

    fn december() -> BillingMonth {
        BillingMonth::containing(at("2026-12-15T12:00:00Z"))
    }

    fn usage(dollars: u32) -> UsageRecord {
        UsageRecord {
            model: "claude-opus-5-5".to_owned(),
            input_tokens: 1_000,
            cache_write_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 200,
            cost: MicroUsd::from_whole_dollars(dollars),
        }
    }

    fn store_with(records: &[(u32, &str)]) -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        for &(dollars, instant) in records {
            store
                .record_usage(&usage(dollars), at(instant))
                .expect("consommation notée");
        }
        store
    }

    #[test]
    fn should_count_later_spend_when_clock_went_back() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let noon = at("2026-12-24T12:00:00Z");
        store.record_usage(&usage(1), noon).expect("enregistrée");
        let mark = store.usage_mark().expect("repère");
        let earlier = at("2026-12-24T11:00:00Z");
        store.record_usage(&usage(2), earlier).expect("enregistrée");

        // Act
        let spent = store.spend_since(mark).expect("dépense lue");

        // Assert
        assert_eq!(spent, usage(2).cost);
    }

    #[test]
    fn should_return_zero_when_no_usage() {
        // Arrange
        let store = store_with(&[]);

        // Act
        let spent = store.monthly_spend(december()).expect("dépense lue");

        // Assert
        assert_eq!(spent, MicroUsd::from_micros(0));
    }

    #[test]
    fn should_sum_costs_when_same_month() {
        // Arrange
        let store = store_with(&[(2, "2026-12-02T10:00:00Z"), (3, "2026-12-20T10:00:00Z")]);

        // Act
        let spent = store.monthly_spend(december()).expect("dépense lue");

        // Assert
        assert_eq!(spent, MicroUsd::from_whole_dollars(5));
    }

    #[test]
    fn should_exclude_other_months_when_summing() {
        // Arrange
        let store = store_with(&[(2, "2026-11-15T10:00:00Z"), (3, "2026-12-20T10:00:00Z")]);

        // Act
        let spent = store.monthly_spend(december()).expect("dépense lue");

        // Assert
        assert_eq!(spent, MicroUsd::from_whole_dollars(3));
    }

    #[test]
    fn should_attach_paris_month_when_utc_still_previous_month() {
        // Arrange
        let store = store_with(&[(4, "2026-11-30T23:30:00Z")]);

        // Act
        let spent = store.monthly_spend(december()).expect("dépense lue");

        // Assert
        assert_eq!(spent, MicroUsd::from_whole_dollars(4));
    }

    #[test]
    fn should_reject_usage_when_tokens_exceed_i64() {
        // Arrange
        let mut store = store_with(&[]);
        let mut huge = usage(1);
        huge.output_tokens = u64::MAX;

        // Act
        let result = store.record_usage(&huge, at("2026-12-02T10:00:00Z"));

        // Assert
        assert!(matches!(result, Err(StorageError::OutOfRange)));
    }

    #[test]
    fn should_claim_alert_when_first_of_month() {
        // Arrange
        let mut store = store_with(&[]);

        // Act
        let claimed = store.claim_budget_alert(at("2026-12-15T12:00:00Z"));

        // Assert
        assert!(claimed.is_ok_and(|claimed| claimed));
    }

    #[test]
    fn should_not_claim_alert_when_already_claimed() {
        // Arrange
        let mut store = store_with(&[]);
        let now = at("2026-12-15T12:00:00Z");
        store.claim_budget_alert(now).expect("alerte réservée");

        // Act
        let claimed = store.claim_budget_alert(now);

        // Assert
        assert!(claimed.is_ok_and(|claimed| !claimed));
    }

    #[test]
    fn should_claim_alert_again_when_new_month() {
        // Arrange
        let mut store = store_with(&[]);
        let now = at("2026-12-15T12:00:00Z");
        store.claim_budget_alert(now).expect("alerte réservée");

        // Act
        let claimed = store.claim_budget_alert(at("2027-01-15T12:00:00Z"));

        // Assert
        assert!(claimed.is_ok_and(|claimed| claimed));
    }

    #[test]
    fn should_refuse_update_when_usage_updated_directly() {
        // Arrange
        let store = store_with(&[(2, "2026-12-02T10:00:00Z")]);

        // Act
        let result = store
            .connection
            .execute("UPDATE usage SET cost_micros = 0", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_refuse_delete_when_budget_alert_deleted_directly() {
        // Arrange
        let mut store = store_with(&[]);
        let now = at("2026-12-15T12:00:00Z");
        store.claim_budget_alert(now).expect("alerte réservée");

        // Act
        let result = store.connection.execute("DELETE FROM budget_alerts", []);

        // Assert
        assert!(result.is_err());
    }
}
