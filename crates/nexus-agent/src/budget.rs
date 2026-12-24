//! Contrôle du budget mensuel avant chaque tour (ADR-0012).

use jiff::Timestamp;
use nexus_core::{BillingMonth, BudgetStatus, MicroUsd, budget_status};
use tokio::sync::mpsc::UnboundedSender;

use crate::error::AgentError;
use crate::events::{TurnEvent, emit};
use crate::store::SharedStore;

/// Plafond d'une exécution, compté depuis un repère de la table des dépenses (ADR-0025).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SpendCap {
    pub(crate) cap: MicroUsd,
    pub(crate) mark: i64,
}

/// Plafond de `cap` pour ce qui sera dépensé à partir de maintenant.
pub(crate) async fn cap_from_now(
    store: &SharedStore,
    cap: MicroUsd,
) -> Result<SpendCap, AgentError> {
    let mark = store.run(|store| store.usage_mark()).await?;
    Ok(SpendCap { cap, mark })
}

/// Vrai si le plafond est atteint ; toujours faux sans plafond.
pub(crate) async fn is_spent(
    store: &SharedStore,
    cap: Option<SpendCap>,
) -> Result<bool, AgentError> {
    let Some(SpendCap { cap, mark }) = cap else {
        return Ok(false);
    };
    let spent = store.run(move |store| store.spend_since(mark)).await?;
    Ok(spent >= cap)
}

/// Dit si le budget est atteint, sans prévenir l'utilisateur ni réserver l'alerte du mois.
pub(crate) async fn is_exhausted(
    store: &SharedStore,
    now: Timestamp,
    budget: Option<MicroUsd>,
) -> Result<bool, AgentError> {
    let month = BillingMonth::containing(now);
    let spent = store.run(move |store| store.monthly_spend(month)).await?;
    Ok(matches!(
        budget_status(spent, budget),
        BudgetStatus::Exhausted
    ))
}

/// Refuse le tour si le budget est atteint ; prévient une fois par mois au seuil d'alerte.
pub(crate) async fn check_budget(
    store: &SharedStore,
    now: Timestamp,
    budget: Option<MicroUsd>,
    events: &UnboundedSender<TurnEvent>,
) -> Result<(), AgentError> {
    if budget.is_none() {
        return Ok(());
    }
    let month = BillingMonth::containing(now);
    let spent = store.run(move |store| store.monthly_spend(month)).await?;
    match budget_status(spent, budget) {
        BudgetStatus::Exhausted => Err(AgentError::BudgetExhausted),
        BudgetStatus::Alert => {
            if store
                .run(move |store| store.claim_budget_alert(now))
                .await?
            {
                emit(events, TurnEvent::BudgetAlert);
            }
            Ok(())
        }
        BudgetStatus::Under => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use nexus_storage::{ProfileStore, UsageRecord};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;

    fn now() -> Timestamp {
        "2026-12-17T12:00:00Z".parse().expect("instant valide")
    }

    fn store_with_spend(dollars: u32) -> SharedStore {
        let mut store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        let usage = UsageRecord {
            model: "claude-opus-5-5".to_owned(),
            input_tokens: 0,
            cache_write_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            cost: MicroUsd::from_whole_dollars(dollars),
        };
        store
            .record_usage(&usage, now())
            .expect("dépense enregistrée");
        SharedStore::new(Arc::new(Mutex::new(store)))
    }

    fn alerts(receiver: &mut UnboundedReceiver<TurnEvent>) -> usize {
        std::iter::from_fn(|| receiver.try_recv().ok()).count()
    }

    #[tokio::test]
    async fn should_refuse_turn_when_budget_exhausted() {
        // Arrange
        let store = store_with_spend(10);
        let (sender, _receiver) = unbounded_channel();

        // Act
        let result = check_budget(
            &store,
            now(),
            Some(MicroUsd::from_whole_dollars(10)),
            &sender,
        )
        .await;

        // Assert
        assert!(matches!(result, Err(AgentError::BudgetExhausted)));
    }

    #[tokio::test]
    async fn should_emit_alert_once_when_threshold_reached_twice() {
        // Arrange
        let store = store_with_spend(9);
        let (sender, mut receiver) = unbounded_channel();
        let budget = Some(MicroUsd::from_whole_dollars(10));
        check_budget(&store, now(), budget, &sender)
            .await
            .expect("tour autorisé");

        // Act
        check_budget(&store, now(), budget, &sender)
            .await
            .expect("tour autorisé");

        // Assert
        assert_eq!(alerts(&mut receiver), 1);
    }

    #[tokio::test]
    async fn should_allow_turn_when_no_budget_set() {
        // Arrange
        let store = store_with_spend(1_000);
        let (sender, _receiver) = unbounded_channel();

        // Act
        let result = check_budget(&store, now(), None, &sender).await;

        // Assert
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_allow_turn_silently_when_spend_under_threshold() {
        // Arrange
        let store = store_with_spend(1);
        let (sender, mut receiver) = unbounded_channel();

        // Act
        let result = check_budget(
            &store,
            now(),
            Some(MicroUsd::from_whole_dollars(10)),
            &sender,
        )
        .await;

        // Assert
        assert!(result.is_ok());
        assert_eq!(alerts(&mut receiver), 0);
    }
}
