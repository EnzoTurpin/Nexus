//! Tests de l'outil qui agit dans une application : ce qui est montré avant l'accord, et ce qui revient.

use std::sync::Mutex;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::MicroUsd;

use super::*;
use crate::control::TargetKind;
use crate::control::test_window::{FakePilot, FakeWindow};
use crate::settings::TurnSettings;
use crate::test_support::{now, reply, settings, tool_context_with};

const EDITOR: TargetKind = TargetKind::Text { multiline: true };

fn setup(mock: &MockHttpClient, lists: &[AppList]) -> (ToolContext, Arc<Mutex<ProfileStore>>) {
    let mut store = ProfileStore::open_in_memory().expect("base ouverte");
    for &list in lists {
        store.choose_app_for_tests(list, "notes", "Bloc-notes");
    }
    let store = Arc::new(Mutex::new(store));
    let mut context = tool_context_with(&store, mock);
    let capabilities = current(&context.settings)
        .capabilities
        .with(Capability::Input);
    use_capabilities(&mut context, capabilities);
    (context, store)
}

fn use_capabilities(context: &mut ToolContext, capabilities: nexus_core::CapabilitySet) {
    let (sender, receiver) = tokio::sync::watch::channel(TurnSettings {
        capabilities,
        ..settings()
    });
    std::mem::forget(sender);
    context.settings = receiver;
}

fn open_window() -> Result<Arc<FakeWindow>, PilotError> {
    Ok(Arc::new(FakeWindow::showing(EDITOR, "Éditeur")))
}

fn call(window: Result<Arc<FakeWindow>, PilotError>, application: &str) -> Box<dyn PreparedCall> {
    let pilot: Arc<dyn WindowPilot> = FakePilot::with(window);
    let input = json!({ "application": application, "task": "Écris bonjour" });
    UseApplication { pilot }
        .prepare(&input)
        .expect("appel valide")
}

fn refusal<T>(result: Result<T, ToolError>) -> Option<&'static str> {
    match result {
        Err(ToolError::Refused(message)) => Some(message),
        _ => None,
    }
}

#[tokio::test]
async fn should_show_task_and_application_when_asking() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);
    let mut call = call(open_window(), "bloc-notes");

    // Act
    let shown = call.summary(&context).await.expect("résumé");

    // Assert
    assert_eq!(shown.action, "tools.control.use");
    assert_eq!(shown.detail, "Écris bonjour");
    assert!(
        shown
            .place
            .is_some_and(|place| place.contains("Bloc-notes"))
    );
}

fn browser_on(address: &str) -> Result<Arc<FakeWindow>, PilotError> {
    let mut window = FakeWindow::showing(EDITOR, "Éditeur");
    window.pages = Mutex::new(vec![vec![address.to_owned()]]);
    Ok(Arc::new(window))
}

#[tokio::test]
async fn should_show_site_when_application_is_a_browser() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);

    // Act
    let mut call = call(browser_on("https://www.exemple.com/a"), "Bloc-notes");
    let shown = call.summary(&context).await.expect("tâche montrée");

    // Assert
    assert_eq!(
        shown.place.as_deref(),
        Some("Bloc-notes (Store) (exemple.com)")
    );
}

#[tokio::test]
async fn should_refuse_before_asking_when_page_is_a_bank() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);

    // Act
    let mut call = call(browser_on("https://www.paypal.com/fr"), "Bloc-notes");
    let refused = refusal(call.summary(&context).await);

    // Assert
    assert!(refused.is_some_and(|message| message.contains("banque")));
}

#[tokio::test]
async fn should_refuse_when_application_is_not_chosen() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), &[]);

    // Act
    let refused = refusal(call(open_window(), "Bloc-notes").summary(&context).await);

    // Assert
    assert_eq!(refused, Some(NOT_CHOSEN));
}

#[tokio::test]
async fn should_refuse_when_application_is_also_blocked() {
    // Arrange
    let lists = [AppList::Controlled, AppList::Blocked];
    let (context, _store) = setup(&MockHttpClient::new(), &lists);

    // Act
    let refused = refusal(call(open_window(), "Bloc-notes").summary(&context).await);

    // Assert
    assert_eq!(refused, Some(NOT_CHOSEN));
}

#[tokio::test]
async fn should_refuse_when_screen_is_not_allowed() {
    // Arrange
    let (mut context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);
    let only_input = settings().capabilities.with(Capability::Input);
    use_capabilities(&mut context, only_input);

    // Act
    let refused = refusal(call(open_window(), "Bloc-notes").summary(&context).await);

    // Assert
    assert_eq!(refused, Some(NO_SCREEN));
}

#[tokio::test]
async fn should_ask_to_open_application_when_it_has_no_window() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);
    let mut call = call(Err(PilotError::NoWindow), "Bloc-notes");

    // Act
    let refused = refusal(call.summary(&context).await);

    // Assert
    assert_eq!(refused, Some(NO_WINDOW));
}

#[tokio::test]
async fn should_do_nothing_when_window_was_never_shown() {
    // Arrange
    let mock = MockHttpClient::new();
    let (context, _store) = setup(&mock, &[AppList::Controlled]);

    // Act
    let gathered = call(open_window(), "Bloc-notes").gather(&context).await;

    // Assert
    assert!(matches!(gathered, Err(ToolError::NotFound)));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_refuse_before_asking_when_budget_is_spent() {
    // Arrange
    let (mut context, _store) = setup(&MockHttpClient::new(), &[AppList::Controlled]);
    context.side.monthly_budget = Some(MicroUsd::from_micros(0));

    // Act
    let shown = call(open_window(), "Bloc-notes").summary(&context).await;

    // Assert
    assert!(shown.is_err());
}

#[tokio::test]
async fn should_return_report_as_data_when_task_ends() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("C'est écrit.", "end_turn"));
    let (context, store) = setup(&mock, &[AppList::Controlled]);
    let mut call = call(open_window(), "Bloc-notes");
    call.summary(&context).await.expect("résumé");
    call.gather(&context).await.expect("tâche finie");

    // Act
    let result = call.execute(&mut store.lock().expect("verrou libre"), now());

    // Assert
    let report: Value = serde_json::from_str(&result.expect("compte rendu")).expect("JSON");
    assert_eq!(
        report,
        json!({ "note": UNTRUSTED, "fin": FINISHED, "gestes": 0, "compte_rendu": "C'est écrit." })
    );
}

#[test]
fn should_refuse_when_task_is_too_long() {
    // Arrange
    let tool = UseApplication {
        pilot: FakePilot::with(open_window()),
    };
    let input = json!({ "application": "Bloc-notes", "task": "a".repeat(601) });

    // Act
    let prepared = tool.prepare(&input);

    // Assert
    assert!(matches!(
        prepared,
        Err(ToolError::InvalidInput(TASK_TOO_LONG))
    ));
}
