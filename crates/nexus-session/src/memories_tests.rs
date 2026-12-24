//! Tests des souvenirs vus depuis les réglages.

use nexus_storage::{MemorySource, StorageError};

use crate::core::with_store;
use crate::error::SessionError;
use crate::ipc::{MemoryDto, MemoryWriterDto, OutsideSourceDto};
use crate::test_support::{Harness, unlocked_harness};

/// Profil ouvert qui a retenu `texts`, du plus ancien au plus récent.
async fn remembering(texts: &'static [&'static str], source: MemorySource) -> Harness {
    let harness = unlocked_harness().await;
    let session = harness.core.active().await.expect("profil ouvert");
    let now = harness.core.clock.now();
    with_store(session, move |store| {
        for text in texts {
            store.remember(text, source, now)?;
        }
        Ok(())
    })
    .await
    .expect("souvenirs retenus");
    harness
}

async fn listed(harness: &Harness) -> Vec<MemoryDto> {
    harness.core.memories().await.expect("souvenirs lus")
}

#[tokio::test]
async fn should_tell_where_memory_comes_from_when_listed() {
    // Arrange
    let mut source = MemorySource::default();
    source.outside.web = true;
    let harness = remembering(&["Le thé coûte 3 €"], source).await;

    // Act
    let memories = listed(&harness).await;

    // Assert
    assert!(memories[0].writer == Some(MemoryWriterDto::Conversation));
    assert_eq!(memories[0].outside, [OutsideSourceDto::Web]);
}

#[tokio::test]
async fn should_link_memories_when_they_look_alike() {
    // Arrange
    let texts = &["Maman aime le thé vert", "Maman aime le thé vert."];
    let harness = remembering(texts, MemorySource::default()).await;

    // Act
    let memories = listed(&harness).await;

    // Assert
    let groups: Vec<_> = memories.iter().map(|memory| memory.group).collect();
    assert_eq!(groups, [Some(0), Some(0)]);
}

#[tokio::test]
async fn should_say_user_wrote_memory_when_corrected() {
    // Arrange
    let harness = remembering(&["Le dentiste est mardi"], MemorySource::default()).await;
    let id = listed(&harness).await[0].id;

    // Act
    let corrected = harness
        .core
        .correct_memory(
            id,
            "Le dentiste est mardi".to_owned(),
            " Le dentiste est jeudi ".to_owned(),
        )
        .await;

    // Assert
    let memories = corrected.expect("souvenir corrigé");
    assert_eq!(memories[0].content, "Le dentiste est jeudi");
    assert!(memories[0].writer == Some(MemoryWriterDto::User));
}

#[tokio::test]
async fn should_keep_source_when_corrected_text_is_the_same() {
    // Arrange
    let mut source = MemorySource::default();
    source.outside.web = true;
    let harness = remembering(&["Le thé coûte 3 €"], source).await;
    let id = listed(&harness).await[0].id;
    let text = "Le thé coûte 3 €".to_owned();

    // Act
    let corrected = harness.core.correct_memory(id, text.clone(), text).await;

    // Assert
    let memories = corrected.expect("rien à changer");
    assert_eq!(memories[0].outside, [OutsideSourceDto::Web]);
}

#[tokio::test]
async fn should_refuse_correction_when_memory_changed_since_shown() {
    // Arrange
    let harness = remembering(&["Le dentiste est mardi"], MemorySource::default()).await;
    let id = listed(&harness).await[0].id;

    // Act
    let corrected = harness
        .core
        .correct_memory(id, "Autre texte".to_owned(), "Le dentiste".to_owned())
        .await;

    // Assert
    assert!(matches!(
        corrected,
        Err(SessionError::Storage(StorageError::MemoryChanged))
    ));
}

#[tokio::test]
async fn should_refuse_correction_when_text_is_too_long() {
    // Arrange
    let harness = remembering(&["thé"], MemorySource::default()).await;

    // Act
    let corrected = harness
        .core
        .correct_memory(1, "thé".to_owned(), "é".repeat(1_001))
        .await;

    // Assert
    assert!(matches!(corrected, Err(SessionError::InvalidMemory)));
}

#[tokio::test]
async fn should_remove_memory_when_forgotten() {
    // Arrange
    let harness = remembering(&["Le dentiste est mardi"], MemorySource::default()).await;
    let id = listed(&harness).await[0].id;

    // Act
    let left = harness
        .core
        .forget_memory(id, "Le dentiste est mardi".to_owned())
        .await;

    // Assert
    assert!(left.expect("souvenir oublié").is_empty());
}

#[tokio::test]
async fn should_refuse_memories_when_no_profile_is_open() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.core.lock_profile().await.expect("verrouillé");

    // Act
    let memories = harness.core.memories().await;

    // Assert
    assert!(matches!(memories, Err(SessionError::NoActiveProfile)));
}
