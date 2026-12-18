//! Tests du journal d'audit tenu par la boucle d'outils.

use std::sync::{Arc, Mutex, OnceLock};

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Capability, Decision, RiskLevel};
use nexus_storage::{ActionOutcome, AuditRecord, MemoryId, ProfileStore, UserResponse};
use serde_json::json;

use super::test_helpers::{
    approving, audit_records, calling, remember_call, send_with, sent_results, tool_agent,
};
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::events::TurnOutcome;
use crate::test_support::{now, reply, settings};

#[tokio::test]
async fn should_audit_approved_success_when_user_approves() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    assert_eq!(
        audit_records(&store),
        [AuditRecord {
            at: now(),
            tool: "remember".to_owned(),
            capability: Capability::Memory,
            risk: RiskLevel::Reversible,
            decision: Decision::Confirm,
            user_response: Some(UserResponse::Approved),
            outcome: ActionOutcome::Succeeded,
            call_id: Some("toolu_1".to_owned()),
        }]
    );
}

/// Confirmateur qui modifie le souvenir 1 pendant la question, puis approuve.
#[derive(Default)]
struct EditingConfirmer(OnceLock<Arc<Mutex<ProfileStore>>>);

impl Confirmer for EditingConfirmer {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        let store = self.0.get().expect("stockage branché");
        store
            .lock()
            .expect("verrou libre")
            .update_memory(MemoryId::from_raw(1), "Le dentiste est lundi", now())
            .expect("souvenir modifié");
        Box::pin(async { ConfirmationAnswer::Approved })
    }
}

#[tokio::test]
async fn should_audit_failure_and_keep_memory_when_changed_during_confirmation() {
    // Arrange
    let mock = MockHttpClient::new();
    let input = json!({ "id": 1, "content": "Le dentiste est jeudi" });
    mock.push_message_stream(calling(&[("toolu_1", "update_memory", input)], "tool_use"));
    mock.push_message_stream(reply("Je relis.", "end_turn"));
    let confirmer = Arc::new(EditingConfirmer::default());
    let (mut agent, store) = tool_agent(&mock, confirmer.clone());
    assert!(confirmer.0.set(Arc::clone(&store)).is_ok());
    let id = store
        .lock()
        .expect("verrou libre")
        .remember("Le dentiste est mardi", now())
        .expect("souvenir retenu");

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
    let content = store
        .lock()
        .expect("verrou libre")
        .memory(id)
        .expect("lu")
        .content;
    assert_eq!(content, "Le dentiste est lundi");
    let record = &audit_records(&store)[0];
    assert_eq!(
        (record.user_response, record.outcome),
        (Some(UserResponse::Approved), ActionOutcome::Failed)
    );
}
