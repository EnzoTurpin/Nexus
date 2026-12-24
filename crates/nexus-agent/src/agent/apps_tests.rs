//! Tests de l'ouverture d'applications par la boucle d'outils : confirmation, blocage et audit.

use std::sync::{Arc, Mutex, OnceLock};

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, Capability};
use nexus_storage::{ActionOutcome, AppList, ProfileStore, UserResponse};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::test_helpers::{approving, audit_records, calling, send_with, sent_results};
use crate::applications::{AppLauncher, LaunchError, OpenableApp};
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::events::TurnOutcome;
use crate::files::Computer;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, agent_with_tools, mock_client, reply, settings};
use crate::tools::registry::ToolRegistry;
use crate::tools::test_launcher::{FakeLauncher, app};

/// Serveur où Claude ouvre `Steam`, puis conclut.
fn opening_steam() -> MockHttpClient {
    let mock = MockHttpClient::new();
    let input = json!({ "name": "Steam" });
    mock.push_message_stream(calling(
        &[("toolu_1", "open_application", input)],
        "tool_use",
    ));
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    mock
}

fn agent(
    mock: &MockHttpClient,
    launcher: &Arc<FakeLauncher>,
    confirmer: Arc<dyn Confirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let launcher: Arc<dyn AppLauncher> = launcher.clone();
    let tools = ToolRegistry::standard(&with_apps(launcher)).expect("registre standard");
    agent_with_tools(mock_client(mock), tools, confirmer)
}

fn with_apps(apps: Arc<dyn AppLauncher>) -> Computer {
    Computer {
        apps,
        ..Computer::none()
    }
}

fn steam(result: Result<(), LaunchError>) -> Arc<FakeLauncher> {
    FakeLauncher::with(vec![app("steam", "Steam")], result)
}

fn free() -> TurnSettings {
    TurnSettings {
        autonomy: Autonomy::Free,
        ..settings()
    }
}

fn outcomes(store: &Mutex<ProfileStore>) -> Vec<(Option<UserResponse>, ActionOutcome)> {
    audit_records(store)
        .iter()
        .map(|record| (record.user_response, record.outcome))
        .collect()
}

#[tokio::test]
async fn should_record_intention_then_success_when_app_opened() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let (mut agent, store) = agent(&mock, &launcher, approving());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    assert_eq!(launcher.opened(), ["steam"]);
    let approved = Some(UserResponse::Approved);
    assert_eq!(
        outcomes(&store),
        [
            (approved, ActionOutcome::Started),
            (approved, ActionOutcome::Succeeded)
        ]
    );
}

#[tokio::test]
async fn should_show_app_and_program_when_asking_confirmation() {
    // Arrange
    let mock = opening_steam();
    let confirmer = approving();
    let (mut agent, _store) = agent(&mock, &steam(Ok(())), confirmer.clone());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    let request = &confirmer.requests()[0];
    assert_eq!(
        (request.text.action, request.text.detail.as_str()),
        ("tools.apps.open", "Steam (steam.exe)")
    );
}

#[tokio::test]
async fn should_open_without_asking_when_autonomy_is_free() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let confirmer = approving();
    let (mut agent, _store) = agent(&mock, &launcher, confirmer.clone());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert!(confirmer.requests().is_empty());
    assert_eq!(launcher.opened(), ["steam"]);
}

#[tokio::test]
async fn should_open_nothing_when_user_rejects() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let rejecting = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));
    let (mut agent, store) = agent(&mock, &launcher, rejecting);

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    assert!(launcher.opened().is_empty());
    assert_eq!(
        outcomes(&store),
        [(Some(UserResponse::Rejected), ActionOutcome::NotRun)]
    );
}

#[tokio::test]
async fn should_open_nothing_when_profile_blocks_app() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let (mut agent, store) = agent(&mock, &launcher, approving());
    store
        .lock()
        .expect("verrou libre")
        .choose_app_for_tests(AppList::Blocked, "steam", "Steam");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert!(launcher.opened().is_empty());
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
}

#[tokio::test]
async fn should_open_nothing_when_capability_withdrawn() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let (mut agent, _store) = agent(&mock, &launcher, approving());
    let without_apps = TurnSettings {
        capabilities: settings().capabilities.without(Capability::Applications),
        ..free()
    };

    // Act
    send_with(&mut agent, &without_apps)
        .await
        .expect("tour terminé");

    // Assert
    assert!(launcher.opened().is_empty());
}

#[tokio::test]
async fn should_record_intention_then_failure_when_windows_refuses() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Err(LaunchError::Declined));
    let (mut agent, store) = agent(&mock, &launcher, approving());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert_eq!(
        outcomes(&store),
        [
            (None, ActionOutcome::Started),
            (None, ActionOutcome::Failed)
        ]
    );
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
}

/// Confirmateur qui bloque Steam pendant la question, puis approuve.
#[derive(Default)]
struct BlockingConfirmer(OnceLock<Arc<Mutex<ProfileStore>>>);

impl Confirmer for BlockingConfirmer {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        let store = self.0.get().expect("stockage branché");
        store.lock().expect("verrou libre").choose_app_for_tests(
            AppList::Blocked,
            "steam",
            "Steam",
        );
        Box::pin(async { ConfirmationAnswer::Approved })
    }
}

#[tokio::test]
async fn should_not_run_when_app_blocked_during_confirmation() {
    // Arrange
    let mock = opening_steam();
    let launcher = steam(Ok(()));
    let confirmer = Arc::new(BlockingConfirmer::default());
    let (mut agent, store) = agent(&mock, &launcher, confirmer.clone());
    assert!(confirmer.0.set(Arc::clone(&store)).is_ok());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    assert!(launcher.opened().is_empty());
    assert_eq!(
        outcomes(&store),
        [(Some(UserResponse::Approved), ActionOutcome::NotRun)]
    );
}

/// Lanceur où l'arrêt d'urgence tombe pendant l'ouverture, avant le lancement. Il garde ce que
/// l'ouverture a vu du jeton.
struct StoppedLauncher {
    stop: CancellationToken,
    saw_stop: Mutex<Option<bool>>,
}

impl AppLauncher for StoppedLauncher {
    fn openable(&self) -> Result<Vec<OpenableApp>, LaunchError> {
        Ok(vec![app("steam", "Steam")])
    }

    fn open(&self, _app: &OpenableApp, cancel: &CancellationToken) -> Result<(), LaunchError> {
        self.stop.cancel();
        *self.saw_stop.lock().expect("verrou libre") = Some(cancel.is_cancelled());
        Err(LaunchError::Cancelled)
    }
}

#[tokio::test]
async fn should_record_cancellation_when_stopped_during_opening() {
    // Arrange
    let mock = opening_steam();
    let stop = CancellationToken::new();
    let launcher = Arc::new(StoppedLauncher {
        stop: stop.clone(),
        saw_stop: Mutex::new(None),
    });
    let shared: Arc<dyn AppLauncher> = launcher.clone();
    let tools = ToolRegistry::standard(&with_apps(shared)).expect("registre standard");
    let (mut agent, store) = agent_with_tools(mock_client(&mock), tools, approving());
    agent.use_settings(free());
    let (sender, _receiver) = unbounded_channel();

    // Act
    let outcome = agent.send("Ouvre Steam", &sender, &stop).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    assert_eq!(
        outcomes(&store),
        [
            (None, ActionOutcome::Started),
            (None, ActionOutcome::Cancelled)
        ]
    );
    assert_eq!(*launcher.saw_stop.lock().expect("verrou libre"), Some(true));
}

/// Serveur où Claude ouvre Steam `count` fois dans la même réponse.
fn opening_steam_times(count: usize) -> MockHttpClient {
    let mock = MockHttpClient::new();
    let ids: Vec<String> = (1..=count).map(|index| format!("toolu_{index}")).collect();
    let calls: Vec<_> = ids
        .iter()
        .map(|id| (id.as_str(), "open_application", json!({ "name": "Steam" })))
        .collect();
    mock.push_message_stream(calling(&calls, "tool_use"));
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    mock
}

#[tokio::test]
async fn should_stop_at_five_openings_when_more_are_asked() {
    // Arrange
    let mock = opening_steam_times(6);
    let launcher = steam(Ok(()));
    let (mut agent, _store) = agent(&mock, &launcher, approving());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert_eq!(launcher.opened().len(), 5);
}

#[tokio::test]
async fn should_not_ask_windows_again_when_user_declined() {
    // Arrange
    let mock = opening_steam_times(2);
    let launcher = steam(Err(LaunchError::Declined));
    let (mut agent, store) = agent(&mock, &launcher, approving());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert_eq!(
        outcomes(&store),
        [
            (None, ActionOutcome::Started),
            (None, ActionOutcome::Failed),
            (None, ActionOutcome::NotRun)
        ]
    );
}
