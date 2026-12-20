//! Nouvelles tentatives après l'échec d'un résumé (ADR-0011) : chaque essai coûte une requête
//! sur toute la conversation, il ne peut pas être relancé à chaque tour.

use nexus_storage::ConversationId;

/// Échecs de suite après lesquels la conversation est archivée.
pub(super) const MAX_FAILURES: u32 = 3;

/// Croissance du contexte attendue avant de retenter une compaction échouée.
pub(super) const RETRY_GROWTH_TOKENS: u64 = 50_000;

/// Suite à donner à un échec.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum AfterFailure {
    /// Le résumé sera retenté plus tard.
    RetryLater,
    /// Trop d'échecs : la conversation doit être archivée.
    GiveUp,
}

/// Échecs de suite d'une conversation, gardés en mémoire : un redémarrage de NEXUS les oublie.
#[derive(Debug, Default)]
pub(super) struct Retry {
    conversation: Option<ConversationId>,
    failures: u32,
    retry_at_tokens: u64,
}

impl Retry {
    /// Taille de contexte à atteindre avant le prochain essai sur `conversation`.
    pub(super) fn threshold(&self, conversation: ConversationId, base: u64) -> u64 {
        if self.conversation == Some(conversation) {
            base.max(self.retry_at_tokens)
        } else {
            base
        }
    }

    /// Compte un échec sur une conversation dont le contexte faisait `tokens` jetons.
    pub(super) fn record_failure(
        &mut self,
        conversation: ConversationId,
        tokens: u64,
    ) -> AfterFailure {
        if self.conversation != Some(conversation) {
            *self = Self {
                conversation: Some(conversation),
                ..Self::default()
            };
        }
        self.failures += 1;
        self.retry_at_tokens = tokens.saturating_add(RETRY_GROWTH_TOKENS);
        if self.failures >= MAX_FAILURES {
            *self = Self::default();
            AfterFailure::GiveUp
        } else {
            AfterFailure::RetryLater
        }
    }

    /// Oublie les échecs après un résumé réussi.
    pub(super) fn record_success(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use nexus_storage::ProfileStore;

    use super::*;
    use crate::configuration::current_configuration;
    use crate::test_support::now;
    use crate::tools::registry::ToolRegistry;

    const BASE: u64 = 200_000;

    fn conversations() -> (ConversationId, ConversationId) {
        let mut store = ProfileStore::open_in_memory().expect("stockage en mémoire");
        let configuration = current_configuration(&ToolRegistry::empty());
        let first = store
            .open_conversation(&configuration, now())
            .expect("conversation ouverte");
        store.archive_conversation(first, now()).expect("archivée");
        let second = store
            .open_conversation(&configuration, now())
            .expect("conversation ouverte");
        (first, second)
    }

    #[test]
    fn should_use_base_threshold_when_no_failure() {
        // Arrange
        let (conversation, _) = conversations();
        let retry = Retry::default();

        // Act
        let threshold = retry.threshold(conversation, BASE);

        // Assert
        assert_eq!(threshold, BASE);
    }

    #[test]
    fn should_wait_for_growth_when_compaction_failed() {
        // Arrange
        let (conversation, _) = conversations();
        let mut retry = Retry::default();
        retry.record_failure(conversation, 210_000);

        // Act
        let threshold = retry.threshold(conversation, BASE);

        // Assert
        assert_eq!(threshold, 260_000);
    }

    #[test]
    fn should_ignore_failures_when_conversation_changed() {
        // Arrange
        let (first, second) = conversations();
        let mut retry = Retry::default();
        retry.record_failure(first, 210_000);

        // Act
        let threshold = retry.threshold(second, BASE);

        // Assert
        assert_eq!(threshold, BASE);
    }

    #[test]
    fn should_give_up_when_third_failure_in_a_row() {
        // Arrange
        let (conversation, _) = conversations();
        let mut retry = Retry::default();
        retry.record_failure(conversation, 210_000);
        retry.record_failure(conversation, 260_000);

        // Act
        let after = retry.record_failure(conversation, 310_000);

        // Assert
        assert_eq!(after, AfterFailure::GiveUp);
    }

    #[test]
    fn should_retry_later_when_success_reset_failures() {
        // Arrange
        let (conversation, _) = conversations();
        let mut retry = Retry::default();
        retry.record_failure(conversation, 210_000);
        retry.record_failure(conversation, 260_000);
        retry.record_success();

        // Act
        let after = retry.record_failure(conversation, 310_000);

        // Assert
        assert_eq!(after, AfterFailure::RetryLater);
    }
}
