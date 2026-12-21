//! Consommation du mois, côté interface (décision D9, ADR-0012).

use nexus_core::{BillingMonth, BudgetStatus, MicroUsd, budget_status};
use serde::Serialize;

/// Où en est la dépense par rapport au budget ; `under` quand aucun budget n'est réglé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BudgetStatusDto {
    Under,
    Alert,
    Exhausted,
}

impl From<BudgetStatus> for BudgetStatusDto {
    fn from(status: BudgetStatus) -> Self {
        match status {
            BudgetStatus::Under => Self::Under,
            BudgetStatus::Alert => Self::Alert,
            BudgetStatus::Exhausted => Self::Exhausted,
        }
    }
}

/// Dépense du profil actif pour le mois de facturation en cours, à l'heure de Paris.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyUsageDto {
    pub year: i16,
    /// De 1 à 12.
    pub month: i8,
    pub spent_micros: u64,
    pub budget_micros: Option<u64>,
    pub status: BudgetStatusDto,
}

impl MonthlyUsageDto {
    pub(crate) fn new(month: BillingMonth, spent: MicroUsd, budget: Option<MicroUsd>) -> Self {
        Self {
            year: month.year(),
            month: month.month(),
            spent_micros: spent.as_micros(),
            budget_micros: budget.map(MicroUsd::as_micros),
            status: budget_status(spent, budget).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn december() -> BillingMonth {
        BillingMonth::containing("2026-12-15T12:00:00Z".parse().expect("instant valide"))
    }

    #[test]
    fn should_serialize_usage_in_camel_case_when_sent() {
        // Arrange
        let usage = MonthlyUsageDto::new(
            december(),
            MicroUsd::from_whole_dollars(9),
            Some(MicroUsd::from_whole_dollars(10)),
        );

        // Act
        let sent = serde_json::to_value(usage).expect("consommation sérialisée");

        // Assert
        assert_eq!(
            sent,
            json!({
                "year": 2026, "month": 12, "spentMicros": 9_000_000,
                "budgetMicros": 10_000_000, "status": "alert"
            })
        );
    }

    #[test]
    fn should_report_under_when_no_budget_is_set() {
        // Act
        let usage = MonthlyUsageDto::new(december(), MicroUsd::from_whole_dollars(500), None);

        // Assert
        assert_eq!(
            (usage.budget_micros, usage.status),
            (None, BudgetStatusDto::Under)
        );
    }

    #[test]
    fn should_report_exhausted_when_spend_reaches_budget() {
        // Act
        let usage = MonthlyUsageDto::new(
            december(),
            MicroUsd::from_whole_dollars(10),
            Some(MicroUsd::from_whole_dollars(10)),
        );

        // Assert
        assert_eq!(usage.status, BudgetStatusDto::Exhausted);
    }
}
