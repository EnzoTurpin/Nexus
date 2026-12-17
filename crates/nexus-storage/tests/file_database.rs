//! Bases sur disque : mode WAL, dossiers créés et données conservées à la réouverture.
//!
//! Ces tests passent par l'API publique, comme l'application : la base d'un profil ne s'ouvre
//! qu'avec la preuve rendue par la vérification de son PIN.

use nexus_storage::{PinCheck, ProfileRegistry, ProfileStore};
use support::{PIN, data_dir, melvyn, now, registry_with_melvyn, unlock, write_one_message};

/// Utilitaires des tests, marqués comme code de test pour les lints.
#[cfg(test)]
mod support {
    use std::path::Path;

    use jiff::Timestamp;
    use nexus_core::{Profile, ProfileId};
    use nexus_storage::{
        Configuration, NewMessage, PinCheck, ProfileRegistry, ProfileStore, Role, UnlockedProfile,
    };
    use tempfile::TempDir;

    pub(crate) const PIN: &str = "4821";

    pub(crate) fn now() -> Timestamp {
        "2026-12-17T10:00:00Z".parse().expect("instant valide")
    }

    pub(crate) fn melvyn() -> ProfileId {
        "melvyn".parse().expect("identifiant valide")
    }

    pub(crate) fn data_dir() -> TempDir {
        TempDir::new().expect("dossier temporaire créé")
    }

    pub(crate) fn registry_with_melvyn(dir: &Path) -> ProfileRegistry {
        let mut registry = ProfileRegistry::open(dir).expect("registre ouvert");
        let profile = Profile::new(melvyn(), "Melvyn".parse().expect("nom valide"));
        registry.create(&profile, now()).expect("profil créé");
        registry
    }

    pub(crate) fn unlock(registry: &mut ProfileRegistry, pin: &str) -> UnlockedProfile {
        match registry
            .verify_pin(&melvyn(), pin, now())
            .expect("PIN vérifié")
        {
            PinCheck::Unlocked(unlocked) => unlocked,
            other => panic!("profil non déverrouillé : {other:?}"),
        }
    }

    pub(crate) fn write_one_message(dir: &Path, unlocked: &UnlockedProfile) -> ProfileStore {
        let mut store = ProfileStore::open(dir, unlocked).expect("base ouverte");
        let configuration = Configuration {
            system: "\"Tu es NEXUS.\"".to_owned(),
            tools: "[]".to_owned(),
        };
        let conversation = store
            .open_conversation(&configuration, now())
            .expect("conversation ouverte");
        let hello = NewMessage {
            role: Role::User,
            body: "{\"content\":\"bonjour\"}".to_owned(),
            search_text: "bonjour".to_owned(),
        };
        store
            .append_message(conversation, &hello, now())
            .expect("message ajouté");
        store
    }
}

#[test]
fn should_create_profiles_folder_when_missing() {
    // Arrange
    let dir = data_dir();
    let unlocked = unlock(&mut registry_with_melvyn(dir.path()), "");

    // Act
    let _store = ProfileStore::open(dir.path(), &unlocked).expect("base ouverte");

    // Assert
    assert!(dir.path().join("profiles").is_dir());
}

#[test]
fn should_use_wal_when_profile_database_is_a_file() {
    // Arrange
    let dir = data_dir();
    let unlocked = unlock(&mut registry_with_melvyn(dir.path()), "");

    // Act
    let _store = write_one_message(dir.path(), &unlocked);

    // Assert
    assert!(
        dir.path()
            .join("profiles")
            .join("melvyn.sqlite-wal")
            .is_file()
    );
}

#[test]
fn should_keep_messages_when_store_is_reopened() {
    // Arrange
    let dir = data_dir();
    let unlocked = unlock(&mut registry_with_melvyn(dir.path()), "");
    drop(write_one_message(dir.path(), &unlocked));
    let store = ProfileStore::open(dir.path(), &unlocked).expect("base rouverte");

    // Act
    let context = store
        .current_conversation()
        .expect("état lu")
        .map(|conversation| store.request_context(conversation).expect("contexte lu"));

    // Assert
    assert_eq!(context.map(|context| context.messages.len()), Some(1));
}

#[test]
fn should_keep_pin_failures_when_registry_is_reopened() {
    // Arrange
    let dir = data_dir();
    let mut registry = registry_with_melvyn(dir.path());
    let unlocked = unlock(&mut registry, "");
    registry.set_pin(&unlocked, PIN).expect("PIN posé");
    for _ in 0..5 {
        let _rejected = registry
            .verify_pin(&melvyn(), "0000", now())
            .expect("PIN vérifié");
    }
    drop(registry);
    let mut reopened = ProfileRegistry::open(dir.path()).expect("registre rouvert");

    // Act
    let check = reopened
        .verify_pin(&melvyn(), PIN, now())
        .expect("PIN vérifié");

    // Assert
    assert!(matches!(check, PinCheck::LockedFor(_)));
}
