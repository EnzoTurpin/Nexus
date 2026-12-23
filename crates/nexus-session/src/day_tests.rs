//! Tests des repères du jour.

use jiff::SignedDuration;
use jiff::civil::date;
use nexus_storage::{ReminderDraft, TaskDraft};
use serde_json::json;

use crate::error::SessionError;
use crate::test_support::{Harness, harness, now, unlocked_harness};

async fn plan(harness: &Harness) {
    let session = harness.core.active().await.expect("session ouverte");
    let mut store = session.store.lock().expect("verrou libre");
    let reminder = ReminderDraft {
        text: "appeler Maman".to_owned(),
        due_at: now() + SignedDuration::from_hours(1),
    };
    store
        .add_reminder(&reminder, now())
        .expect("rappel programmé");
    for (title, due) in [("ranger", None), ("dossier", Some(date(2026, 12, 24)))] {
        let task = TaskDraft {
            title: title.to_owned(),
            due,
        };
        store.add_task(&task, now()).expect("tâche ajoutée");
    }
}

#[tokio::test]
async fn should_give_next_reminder_and_open_tasks_when_profile_open() {
    // Arrange
    let harness = unlocked_harness().await;
    plan(&harness).await;

    // Act
    let summary = harness.core.day_summary().await.expect("repères lus");

    // Assert
    assert_eq!(
        serde_json::to_value(summary).expect("repères sérialisés"),
        json!({
            "nextReminder": { "text": "appeler Maman", "dueAt": "2026-12-20T11:00:00Z" },
            "openTasks": 2,
            "nextTaskDue": "2026-12-24"
        })
    );
}

#[tokio::test]
async fn should_give_empty_summary_when_nothing_planned() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let summary = harness.core.day_summary().await.expect("repères lus");

    // Assert
    assert_eq!(
        serde_json::to_value(summary).expect("repères sérialisés"),
        json!({ "nextReminder": null, "openTasks": 0, "nextTaskDue": null })
    );
}

#[tokio::test]
async fn should_refuse_summary_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();

    // Act
    let summary = harness.core.day_summary().await;

    // Assert
    assert!(matches!(summary, Err(SessionError::NoActiveProfile)));
}
