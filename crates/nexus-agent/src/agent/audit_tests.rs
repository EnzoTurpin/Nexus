//! Tests du journal d'audit tenu par la boucle d'outils.

use std::sync::{Arc, Mutex, OnceLock};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaToolUseBlock;
use nexus_core::{Capability, Decision, RiskLevel};
use nexus_storage::{
    ActionOutcome, AuditRecord, MemoryId, ProfileStore, StorageError, UserResponse,
};
use serde_json::json;

use super::series::Stop;
use super::test_helpers::{
    approving, audit_records, calling, remember_call, send_with, sent_results, tool_agent,
};
use super::tool_call::CallAnswer;
use super::turn::TurnState;
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::test_support::{FakeConfirmer, now, reply, settings};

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
            .update_memory(
                MemoryId::from_raw(1),
                "Le dentiste est lundi",
                nexus_storage::MemorySource::default(),
                now(),
            )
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
        .remember(
            "Le dentiste est mardi",
            nexus_storage::MemorySource::default(),
            now(),
        )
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

/// Issues consignées, de la plus ancienne à la plus récente.
fn outcomes(store: &Mutex<ProfileStore>) -> Vec<(Decision, Option<UserResponse>, ActionOutcome)> {
    audit_records(store)
        .iter()
        .map(|record| (record.decision, record.user_response, record.outcome))
        .collect()
}

async fn audited_turn(
    replies: Vec<anthropic::types::beta::messages::BetaMessage>,
    confirmer: Arc<dyn Confirmer>,
    settings: &crate::settings::TurnSettings,
) -> Vec<(Decision, Option<UserResponse>, ActionOutcome)> {
    let mock = MockHttpClient::new();
    for reply in replies {
        mock.push_message_stream(reply);
    }
    let (mut agent, store) = tool_agent(&mock, confirmer);
    let _outcome = send_with(&mut agent, settings).await;
    outcomes(&store)
}

#[tokio::test]
async fn should_audit_rejection_when_user_rejects() {
    // Arrange
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));
    let replies = vec![remember_call("thé"), reply("D'accord.", "end_turn")];

    // Act
    let audited = audited_turn(replies, confirmer, &settings()).await;

    // Assert
    assert_eq!(
        audited,
        [(
            Decision::Confirm,
            Some(UserResponse::Rejected),
            ActionOutcome::NotRun
        )]
    );
}

#[tokio::test]
async fn should_audit_denial_when_capability_not_consented() {
    // Arrange
    let no_memory = crate::settings::TurnSettings {
        capabilities: nexus_core::CapabilitySet::empty(),
        ..settings()
    };
    let replies = vec![remember_call("thé"), reply("Impossible.", "end_turn")];

    // Act
    let audited = audited_turn(replies, approving(), &no_memory).await;

    // Assert
    assert_eq!(audited, [(Decision::Deny, None, ActionOutcome::NotRun)]);
}

#[tokio::test]
async fn should_audit_invalid_input_as_not_run_when_input_invalid() {
    // Arrange
    let replies = vec![
        remember_call("ligne\nsuivante"),
        reply("Pardon.", "end_turn"),
    ];

    // Act
    let audited = audited_turn(replies, approving(), &settings()).await;

    // Assert
    assert_eq!(audited, [(Decision::Confirm, None, ActionOutcome::NotRun)]);
}

#[tokio::test]
async fn should_not_audit_call_when_tool_unknown() {
    // Arrange
    let unknown = calling(&[("toolu_1", "format_disk", json!({}))], "tool_use");
    let replies = vec![unknown, reply("Pardon.", "end_turn")];

    // Act
    let audited = audited_turn(replies, approving(), &settings()).await;

    // Assert
    assert!(audited.is_empty());
}

#[tokio::test]
async fn should_audit_cut_calls_as_not_run_when_reply_truncated() {
    // Arrange
    let cut = calling(
        &[("toolu_1", "remember", json!({ "content": "thé" }))],
        "max_tokens",
    );

    // Act
    let audited = audited_turn(vec![cut], approving(), &settings()).await;

    // Assert
    assert_eq!(audited, [(Decision::Confirm, None, ActionOutcome::NotRun)]);
}

#[tokio::test]
async fn should_answer_and_audit_calls_when_stop_reason_unexpected() {
    // Arrange
    let mock = MockHttpClient::new();
    let input = json!({ "content": "thé" });
    mock.push_message_stream(calling(&[("toolu_1", "remember", input)], "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(
        outcome,
        Err(crate::error::AgentError::InvalidResponse)
    ));
    assert_eq!(
        super::test_helpers::stored_roles(&store).last(),
        Some(&nexus_storage::Role::User)
    );
    assert_eq!(
        outcomes(&store),
        [(Decision::Confirm, None, ActionOutcome::NotRun)]
    );
}

#[tokio::test]
async fn should_audit_unexecuted_calls_when_tool_iterations_reach_limit() {
    // Arrange
    let search = || {
        let input = json!({ "query": "thé" });
        calling(&[("toolu_1", "search_memories", input)], "tool_use")
    };
    let replies = (0..=super::limits::MAX_TOOL_ITERATIONS)
        .map(|_| search())
        .collect();

    // Act
    let audited = audited_turn(replies, approving(), &settings()).await;

    // Assert
    let executed = (Decision::Allow, None, ActionOutcome::Succeeded);
    let mut expected = vec![executed; super::limits::MAX_TOOL_ITERATIONS];
    expected.push((Decision::Allow, None, ActionOutcome::NotRun));
    assert_eq!(audited, expected);
}

#[tokio::test]
async fn should_audit_call_as_failed_when_its_transaction_rolled_back() {
    // Arrange
    let mock = MockHttpClient::new();
    let (agent, store) = tool_agent(&mock, approving());
    let tool = agent.tools.get("remember").expect("outil enregistré");
    let audit =
        super::call_audit::CallAudit::for_tool(tool, &TurnState::default().guarded(settings()));
    let call: BetaToolUseBlock = serde_json::from_value(json!({
        "type": "tool_use", "id": "toolu_1", "name": "remember", "input": {}
    }))
    .expect("appel valide");
    let rolled_back = Err(AgentError::Storage(StorageError::CorruptValue));

    // Act
    let settled = agent
        .settle_execution(
            audit,
            Some(UserResponse::Approved),
            &call,
            rolled_back,
            &mut TurnState::default(),
        )
        .await;

    // Assert
    assert!(matches!(
        settled,
        Ok(CallAnswer::Halted {
            stop: Stop::System(AgentError::Storage(_)),
            ..
        })
    ));
    let outcomes: Vec<ActionOutcome> = audit_records(&store)
        .iter()
        .map(|record| record.outcome)
        .collect();
    assert_eq!(outcomes, [ActionOutcome::Failed]);
}
