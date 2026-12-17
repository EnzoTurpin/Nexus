//! Budget mensuel d'un profil (ADR-0012).
//!
//! Les montants sont des micro-dollars entiers : pas de flottant, donc pas d'arrondi qui dérive au
//! fil des requêtes. Un profil sans budget n'est jamais bloqué ; un budget de zéro le bloque, ce
//! qui permet de couper volontairement un profil.

/// Montant en millionièmes de dollar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MicroUsd(u64);

impl MicroUsd {
    const PER_DOLLAR: u64 = 1_000_000;

    /// Montant de `micros` millionièmes de dollar.
    #[must_use]
    pub const fn from_micros(micros: u64) -> Self {
        Self(micros)
    }

    /// Montant de `dollars` dollars ronds.
    #[must_use]
    pub const fn from_whole_dollars(dollars: u32) -> Self {
        // Un u32 de dollars tient toujours dans un u64 de micro-dollars.
        Self(dollars as u64 * Self::PER_DOLLAR)
    }

    /// Valeur en millionièmes de dollar.
    #[must_use]
    pub const fn as_micros(self) -> u64 {
        self.0
    }

    /// Somme plafonnée au plus grand montant représentable.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// Base des pourcentages.
const PERCENT: u128 = 100;

/// Pourcentage du budget à partir duquel l'utilisateur est prévenu.
pub const BUDGET_ALERT_PERCENT: u64 = 80;

/// Position de la dépense du mois par rapport au budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BudgetStatus {
    /// Sous le seuil d'alerte, ou pas de budget.
    Under,
    /// Seuil d'alerte atteint : prévenir l'utilisateur. Ce statut revient à chaque calcul ;
    /// l'appelant retient qu'il a déjà prévenu ce mois-ci (ADR-0012 : une fois par mois).
    Alert,
    /// Budget atteint : refuser les nouvelles requêtes.
    Exhausted,
}

/// Situe `spent`, la dépense du mois, par rapport à `budget`.
#[must_use]
pub fn budget_status(spent: MicroUsd, budget: Option<MicroUsd>) -> BudgetStatus {
    let Some(budget) = budget else {
        return BudgetStatus::Under;
    };
    if spent >= budget {
        return BudgetStatus::Exhausted;
    }
    // En u128, le produit par 100 ne peut pas déborder.
    let spent_scaled = u128::from(spent.as_micros()) * PERCENT;
    let threshold = u128::from(budget.as_micros()) * u128::from(BUDGET_ALERT_PERCENT);
    if spent_scaled >= threshold {
        BudgetStatus::Alert
    } else {
        BudgetStatus::Under
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: MicroUsd = MicroUsd::from_whole_dollars(10);

    #[test]
    fn should_be_under_when_no_budget_set() {
        // Arrange
        let spent = MicroUsd::from_whole_dollars(1_000);

        // Act
        let status = budget_status(spent, None);

        // Assert
        assert_eq!(status, BudgetStatus::Under);
    }

    #[test]
    fn should_be_under_when_spend_below_80_percent() {
        // Arrange
        let spent = MicroUsd::from_micros(7_999_999);

        // Act
        let status = budget_status(spent, Some(BUDGET));

        // Assert
        assert_eq!(status, BudgetStatus::Under);
    }

    #[test]
    fn should_alert_when_spend_exactly_80_percent() {
        // Arrange
        let spent = MicroUsd::from_whole_dollars(8);

        // Act
        let status = budget_status(spent, Some(BUDGET));

        // Assert
        assert_eq!(status, BudgetStatus::Alert);
    }

    #[test]
    fn should_alert_when_spend_just_below_100_percent() {
        // Arrange
        let spent = MicroUsd::from_micros(9_999_999);

        // Act
        let status = budget_status(spent, Some(BUDGET));

        // Assert
        assert_eq!(status, BudgetStatus::Alert);
    }

    #[test]
    fn should_be_exhausted_when_spend_exactly_100_percent() {
        // Arrange
        let spent = BUDGET;

        // Act
        let status = budget_status(spent, Some(BUDGET));

        // Assert
        assert_eq!(status, BudgetStatus::Exhausted);
    }

    #[test]
    fn should_be_exhausted_when_spend_above_budget() {
        // Arrange
        let spent = MicroUsd::from_whole_dollars(12);

        // Act
        let status = budget_status(spent, Some(BUDGET));

        // Assert
        assert_eq!(status, BudgetStatus::Exhausted);
    }

    #[test]
    fn should_be_exhausted_when_budget_is_zero() {
        // Arrange
        let spent = MicroUsd::default();

        // Act
        let status = budget_status(spent, Some(MicroUsd::default()));

        // Assert
        assert_eq!(status, BudgetStatus::Exhausted);
    }

    #[test]
    fn should_not_overflow_when_spend_near_u64_max() {
        // Arrange
        let budget = MicroUsd::from_micros(u64::MAX);
        let spent = MicroUsd::from_micros(u64::MAX - 1);

        // Act
        let status = budget_status(spent, Some(budget));

        // Assert
        assert_eq!(status, BudgetStatus::Alert);
    }

    #[test]
    fn should_convert_whole_dollars_to_micros_when_created() {
        // Arrange
        let dollars = 3;

        // Act
        let amount = MicroUsd::from_whole_dollars(dollars);

        // Assert
        assert_eq!(amount.as_micros(), 3_000_000);
    }

    #[test]
    fn should_saturate_when_adding_beyond_max() {
        // Arrange
        let amount = MicroUsd::from_micros(u64::MAX);

        // Act
        let sum = amount.saturating_add(MicroUsd::from_micros(1));

        // Assert
        assert_eq!(sum, MicroUsd::from_micros(u64::MAX));
    }
}
