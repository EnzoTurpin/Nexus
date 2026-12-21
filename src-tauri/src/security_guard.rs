//! Gardes de la configuration de sécurité : ce que la webview peut appeler (capabilities), la
//! configuration Tauri (CSP, prototypes figés), et les événements globaux, qui ne portent
//! jamais de contenu (ADR-0014).

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Seules permissions accordées à la fenêtre : écouter l'arrêt d'urgence. Toute autre, même
/// un ensemble comme `core:default`, laisserait la webview émettre un faux `emergency-stop`,
/// retirer le raccourci ou piloter les fenêtres.
const ALLOWED_PERMISSIONS: [&str; 2] = ["core:event:allow-listen", "core:event:allow-unlisten"];

/// Seule émission d'événement global autorisée : l'arrêt d'urgence, sans charge.
const ALLOWED_EMIT: &str = "app.emit(EVENT, ())";

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).expect("fichier JSON lisible");
    serde_json::from_str(&text).expect("JSON valide")
}

fn capability_files() -> Vec<PathBuf> {
    std::fs::read_dir(manifest_dir().join("capabilities"))
        .expect("dossier des capabilities lisible")
        .map(|entry| entry.expect("entrée lisible").path())
        .collect()
}

/// Défauts d'une capability, en mots ; vide si elle respecte la liste blanche.
fn capability_faults(capability: &Value) -> Vec<String> {
    let mut faults = Vec::new();
    if capability["windows"] != serde_json::json!(["main"]) {
        faults.push("fenêtres autres que main".to_owned());
    }
    for field in ["webviews", "remote", "platforms"] {
        if !capability[field].is_null() {
            faults.push(format!("champ {field} présent"));
        }
    }
    let permissions = capability["permissions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for permission in permissions {
        let allowed = permission
            .as_str()
            .is_some_and(|name| ALLOWED_PERMISSIONS.contains(&name));
        if !allowed {
            faults.push(format!("permission refusée : {permission}"));
        }
    }
    faults
}

fn rust_sources(directory: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(directory).expect("dossier source lisible");
    entries
        .map(|entry| entry.expect("entrée lisible").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_sources(&path)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// Lignes qui émettent un événement global par l'API de Tauri.
fn emit_lines(source: &str) -> Vec<String> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| {
            [".emit(", ".emit_to(", ".emit_filter(", ".emit_str("]
                .iter()
                .any(|call| line.contains(call))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn should_grant_only_listen_permissions_when_capabilities_read() {
    // Arrange
    let files = capability_files();

    // Act
    let faults: Vec<String> = files
        .iter()
        .flat_map(|file| capability_faults(&read_json(file)))
        .collect();

    // Assert
    assert_eq!(files.len(), 1, "une seule capability attendue : {files:?}");
    assert!(faults.is_empty(), "capability trop large : {faults:?}");
}

#[test]
fn should_refuse_aggregate_permission_when_checking_capability() {
    // Arrange
    let capability = serde_json::json!({ "windows": ["main"], "permissions": ["core:default"] });

    // Act
    let faults = capability_faults(&capability);

    // Assert
    assert_eq!(faults.len(), 1);
}

#[test]
fn should_refuse_remote_origin_when_checking_capability() {
    // Arrange
    let capability = serde_json::json!({
        "windows": ["main"],
        "remote": { "urls": ["https://example.com"] },
        "permissions": []
    });

    // Act
    let faults = capability_faults(&capability);

    // Assert
    assert_eq!(faults, ["champ remote présent"]);
}

#[test]
fn should_keep_strict_security_settings_when_configuration_read() {
    // Arrange
    let config = read_json(&manifest_dir().join("tauri.conf.json"));
    let app = &config["app"];
    let csp = app["security"]["csp"]
        .as_str()
        .expect("CSP de production présente");

    // Act
    let unsafe_sources: Vec<&str> = ["'unsafe-inline'", "'unsafe-eval'", " * ", " *;"]
        .into_iter()
        .filter(|source| csp.contains(source))
        .collect();

    // Assert
    assert!(
        unsafe_sources.is_empty(),
        "CSP trop large : {unsafe_sources:?}"
    );
    assert_eq!(app["security"]["freezePrototype"], true);
    assert!(
        app["security"]["capabilities"].is_null(),
        "capability déclarée en ligne"
    );
    assert_ne!(app["withGlobalTauri"], true, "API Tauri exposée en global");
    assert_eq!(
        app["windows"][0]["dragDropEnabled"], false,
        "chemins glissés exposés"
    );
}

#[test]
fn should_emit_only_payloadless_emergency_stop_when_sources_scanned() {
    // Arrange
    let sources = rust_sources(&manifest_dir().join("src"));

    // Act
    let emits: Vec<String> = sources
        .iter()
        .filter(|path| !path.ends_with("security_guard.rs"))
        .map(|path| std::fs::read_to_string(path).expect("source lisible"))
        .flat_map(|source| emit_lines(&source))
        .collect();

    // Assert
    assert_eq!(emits.len(), 1, "émissions d'événements : {emits:?}");
    assert!(
        emits.iter().all(|line| line.contains(ALLOWED_EMIT)),
        "{emits:?}"
    );
}

/// Couples (fichier, empreinte) du tableau de `src/assets/fonts/SOURCES.md`.
fn recorded_fonts(sources: &str) -> Vec<(String, String)> {
    sources
        .lines()
        .filter(|line| line.contains(".woff2"))
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .split('|')
                .map(|cell| cell.trim().trim_matches('`'))
                .collect();
            Some(((*cells.get(1)?).to_owned(), (*cells.get(3)?).to_owned()))
        })
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn should_match_recorded_digest_when_fonts_read() {
    // Arrange
    let fonts = manifest_dir().join("../src/assets/fonts");
    let sources = std::fs::read_to_string(fonts.join("SOURCES.md")).expect("SOURCES.md lisible");
    let recorded = recorded_fonts(&sources);
    let embedded = std::fs::read_dir(&fonts)
        .expect("dossier des polices lisible")
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.path().extension().is_some_and(|e| e == "woff2"))
        })
        .count();

    // Act
    let mismatched: Vec<&String> = recorded
        .iter()
        .filter(|(file, digest)| {
            let bytes = std::fs::read(fonts.join(file)).expect("police lisible");
            sha256_hex(&bytes) != *digest
        })
        .map(|(file, _)| file)
        .collect();

    // Assert
    assert_eq!(recorded.len(), embedded, "police sans provenance consignée");
    assert!(
        mismatched.is_empty(),
        "empreinte différente : {mismatched:?}"
    );
}
