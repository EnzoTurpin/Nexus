//! Tests des modèles, sur un petit fichier servi par un serveur local.

use std::sync::Mutex;

use tempfile::TempDir;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use super::*;

/// Empreinte de « bonjour ».
const FILES: &[ModelFile] = &[ModelFile {
    name: "a.onnx",
    size: 7,
    sha256: "2cb4b1431b84ec15d35ed83bb927e27e8967d75f4bcd9cc4b25c8d879ae23e18",
}];

/// Serveur qui répond `body` à la première requête ; rend son adresse.
async fn serve(status: &'static str, body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("port libre");
    let address = listener.local_addr().expect("adresse connue");
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("connexion reçue");
        let mut request = [0; 1024];
        let read = socket.read(&mut request).await.expect("requête lue");
        assert!(read > 0);
        let length = body.len();
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
        );
        socket.write_all(reply.as_bytes()).await.expect("réponse");
    });
    format!("http://{address}")
}

fn store(dir: &TempDir, source: String) -> ModelStore {
    ModelStore {
        folder: dir.path().join("modele"),
        source,
        files: FILES,
        https_only: false,
    }
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("dossier temporaire")
}

/// Noms des fichiers du dossier des modèles.
fn left_in(store: &ModelStore) -> Vec<String> {
    fs::read_dir(&store.folder)
        .expect("dossier lu")
        .map(|entry| entry.expect("entrée lue").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

#[tokio::test]
async fn should_install_model_when_digest_matches() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("200 OK", "bonjour").await);
    let progress = Mutex::new(Vec::new());

    // Act
    let installed = store
        .install(
            &|bytes| progress.lock().expect("verrou libre").push(bytes),
            &CancellationToken::new(),
        )
        .await;

    // Assert
    assert_eq!(installed, Ok(()));
    assert!(store.is_installed());
    assert_eq!(store.verify(), Ok(()));
    assert_eq!(progress.lock().expect("verrou libre").last(), Some(&7));
}

#[tokio::test]
async fn should_keep_nothing_when_digest_differs() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("200 OK", "bonsoir").await);

    // Act
    let installed = store.install(&|_| {}, &CancellationToken::new()).await;

    // Assert
    assert_eq!(installed, Err(VoiceError::Download));
    assert!(left_in(&store).is_empty());
}

#[tokio::test]
async fn should_refuse_model_when_longer_than_expected() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("200 OK", "bonjour et plus").await);

    // Act
    let installed = store.install(&|_| {}, &CancellationToken::new()).await;

    // Assert
    assert_eq!(installed, Err(VoiceError::Download));
}

#[tokio::test]
async fn should_fail_when_source_answers_error() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("404 Not Found", "").await);

    // Act
    let installed = store.install(&|_| {}, &CancellationToken::new()).await;

    // Assert
    assert_eq!(installed, Err(VoiceError::Download));
}

#[tokio::test]
async fn should_stop_when_download_cancelled() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("200 OK", "bonjour").await);
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let installed = store.install(&|_| {}, &cancel).await;

    // Assert
    assert_eq!(installed, Err(VoiceError::Cancelled));
    assert!(!store.is_installed());
}

#[tokio::test]
async fn should_refuse_plain_http_when_store_is_the_real_one() {
    // Arrange
    let dir = folder();
    let mut store = store(&dir, serve("200 OK", "bonjour").await);
    store.https_only = true;

    // Act
    let installed = store.install(&|_| {}, &CancellationToken::new()).await;

    // Assert
    assert_eq!(installed, Err(VoiceError::Download));
}

#[test]
fn should_remove_model_when_modified_after_install() {
    // Arrange
    let dir = folder();
    let store = store(&dir, String::new());
    fs::create_dir_all(&store.folder).expect("dossier créé");
    fs::write(store.folder.join("a.onnx"), "bonsoir").expect("modèle modifié");

    // Act
    let verified = store.verify();

    // Assert
    assert_eq!(verified, Err(VoiceError::ModelsMissing));
    assert!(!store.is_installed());
}

#[test]
fn should_not_be_installed_when_file_incomplete() {
    // Arrange
    let dir = folder();
    let store = store(&dir, String::new());
    fs::create_dir_all(&store.folder).expect("dossier créé");
    fs::write(store.folder.join("a.onnx"), "bon").expect("modèle incomplet");

    // Act
    let installed = store.is_installed();

    // Assert
    assert!(!installed);
}

#[test]
fn should_pin_https_revision_when_listening_models_described() {
    // Act
    let store = ModelStore::listening(Path::new("modeles"));

    // Assert
    assert!(store.https_only && store.source.starts_with("https://"));
    assert_eq!(store.total_bytes(), 671_607_391);
}

#[test]
fn should_pin_https_revision_when_speaking_models_described() {
    // Act
    let store = ModelStore::speaking(Path::new("modeles"));

    // Assert
    assert!(store.https_only && store.source.starts_with("https://"));
    assert_eq!(store.total_bytes(), 145_295_768);
}

#[tokio::test]
async fn should_miss_nothing_when_model_installed() {
    // Arrange
    let dir = folder();
    let store = store(&dir, serve("200 OK", "bonjour").await);
    let before = store.missing_bytes();

    // Act
    store
        .install(&|_| {}, &CancellationToken::new())
        .await
        .expect("modèle installé");

    // Assert
    assert_eq!((before, store.missing_bytes()), (7, 0));
}
