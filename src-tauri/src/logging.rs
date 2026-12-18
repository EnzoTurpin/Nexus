//! Journaux de NEXUS : un fichier par jour dans le dossier de logs de l'application. Le jour
//! change à minuit UTC (1 h ou 2 h à Paris), heure à laquelle un nouveau fichier commence.
//!
//! Règle du projet : on journalise des événements et des identifiants techniques, jamais le
//! contenu des conversations ni de donnée personnelle.

use std::env::VarError;
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager as _, Runtime};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{InitError, RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::ParseError;
use tracing_subscriber::util::{SubscriberInitExt as _, TryInitError};

/// Variable d'environnement qui règle le filtre des journaux.
const FILTER_VARIABLE: &str = "RUST_LOG";
/// Filtre appliqué quand la variable est absente, vide ou invalide : les avertissements de toutes
/// les dépendances (Tauri, WebView2…) et les informations de NEXUS.
const DEFAULT_FILTER: &str = "warn,nexus=info";
/// Directive ajoutée à tout filtre lu dans `RUST_LOG` : la cible `anthropic::http::body` du SDK
/// journalise au niveau `trace` le corps des requêtes, donc les conversations, sans les masquer.
const SILENCED_REQUEST_BODIES: &str = "anthropic::http::body=off";
/// Nombre de fichiers journaliers conservés : les plus anciens sont supprimés.
const MAX_LOG_FILES: usize = 14;
/// Vrai pour une compilation de développement. En production, `RUST_LOG` est ignorée : un
/// `RUST_LOG=trace` posé par un autre programme de la session ferait écrire dans les journaux le
/// détail des requêtes des dépendances, conversations comprises. Le message d'une panique est
/// aussi masqué, car il peut recopier du texte de l'utilisateur ou un chemin de son profil.
const IS_DEVELOPMENT_BUILD: bool = cfg!(debug_assertions);

/// Échec de la mise en place des journaux.
#[derive(Debug, thiserror::Error)]
pub enum LoggingError {
    #[error("dossier des journaux introuvable")]
    Directory(#[source] tauri::Error),
    #[error("impossible de créer le dossier des journaux")]
    CreateDirectory(#[source] std::io::Error),
    #[error("impossible de créer le fichier journal")]
    Appender(#[from] InitError),
    #[error("un abonné tracing est déjà installé")]
    Subscriber(#[from] TryInitError),
}

/// Garde l'écrivain asynchrone en vie. La relâcher écrit sur le disque les journaux en attente.
pub struct LogGuard(Mutex<Option<WorkerGuard>>);

impl LogGuard {
    fn flush(&self) {
        // Un verrou empoisonné contient toujours la garde : la vider reste sans danger.
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        drop(slot.take());
    }
}

/// Installe l'abonné tracing et le hook de panique.
///
/// # Errors
///
/// Renvoie une erreur si le dossier des journaux est introuvable ou ne peut pas être créé, si le
/// fichier ne peut pas être créé ou si un abonné est déjà installé.
pub fn init<R: Runtime>(app: &AppHandle<R>) -> Result<LogGuard, LoggingError> {
    let directory = app.path().app_log_dir().map_err(LoggingError::Directory)?;
    // tracing-appender purge les anciens fichiers avant de créer le dossier : sans lui, le tout
    // premier lancement afficherait une erreur de lecture sur la sortie d'erreur.
    std::fs::create_dir_all(&directory).map_err(LoggingError::CreateDirectory)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("nexus")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(&directory)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let choice = choose_filter(read_filter_variable(IS_DEVELOPMENT_BUILD));

    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(choice.filter)
        .finish()
        .try_init()?;

    if let Some(warning) = choice.warning {
        tracing::warn!(
            variable = FILTER_VARIABLE,
            fallback = DEFAULT_FILTER,
            "{warning}"
        );
    }
    install_panic_hook();
    Ok(LogGuard(Mutex::new(Some(guard))))
}

/// Écrit sur le disque les journaux encore en mémoire. À appeler à la fermeture de NEXUS.
pub fn flush<R: Runtime>(app: &AppHandle<R>) {
    if let Some(guard) = app.try_state::<LogGuard>() {
        guard.flush();
    }
}

/// Filtre retenu au démarrage, avec l'avertissement à journaliser s'il a fallu se rabattre.
struct FilterChoice {
    filter: EnvFilter,
    warning: Option<String>,
}

fn read_filter_variable(allowed: bool) -> Result<String, VarError> {
    if allowed {
        std::env::var(FILTER_VARIABLE)
    } else {
        Err(VarError::NotPresent)
    }
}

fn choose_filter(variable: Result<String, VarError>) -> FilterChoice {
    match variable {
        // Une valeur vide serait acceptée par EnvFilter et couperait les journaux sans prévenir.
        Ok(value) if value.trim().is_empty() => default_filter(None),
        Ok(value) => match EnvFilter::try_new(&value).and_then(silence_request_bodies) {
            Ok(filter) => FilterChoice {
                filter,
                warning: None,
            },
            Err(error) => default_filter(Some(format!(
                "filtre de journaux invalide ({error}), filtre par défaut appliqué"
            ))),
        },
        Err(VarError::NotPresent) => default_filter(None),
        Err(VarError::NotUnicode(_)) => default_filter(Some(
            "filtre de journaux illisible (pas en UTF-8), filtre par défaut appliqué".to_owned(),
        )),
    }
}

fn silence_request_bodies(filter: EnvFilter) -> Result<EnvFilter, ParseError> {
    Ok(filter.add_directive(SILENCED_REQUEST_BODIES.parse()?))
}

fn default_filter(warning: Option<String>) -> FilterChoice {
    FilterChoice {
        filter: EnvFilter::new(DEFAULT_FILTER),
        warning,
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map_or_else(
            || "inconnu".to_owned(),
            |l| format!("{}:{}", l.file(), l.line()),
        );
        let message = panic_message(info.payload_as_str(), IS_DEVELOPMENT_BUILD);
        tracing::error!(target: "nexus::panic", %location, "panique : {message}");
        previous(info);
    }));
}

fn panic_message(payload: Option<&str>, reveal: bool) -> &str {
    match payload {
        _ if !reveal => "message masqué en production",
        Some(message) => message,
        None => "message non textuel",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EnvFilter réordonne les directives : on compare des formes normalisées.
    fn normalized(filter: &str) -> String {
        EnvFilter::new(filter).to_string()
    }

    #[test]
    fn should_use_the_variable_when_it_holds_a_valid_filter() {
        // Arrange
        let variable = Ok("nexus=debug".to_owned());

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(
            choice.filter.to_string(),
            normalized(&format!("nexus=debug,{SILENCED_REQUEST_BODIES}"))
        );
        assert!(choice.warning.is_none());
    }

    #[test]
    fn should_silence_request_bodies_when_the_variable_enables_sdk_traces() {
        // Arrange
        let variable = Ok("anthropic::http::body=trace,anthropic=trace".to_owned());

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(
            choice.filter.to_string(),
            normalized(&format!("anthropic=trace,{SILENCED_REQUEST_BODIES}"))
        );
    }

    #[test]
    fn should_fall_back_silently_when_the_variable_is_absent() {
        // Arrange
        let variable = Err(VarError::NotPresent);

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(choice.filter.to_string(), normalized(DEFAULT_FILTER));
        assert!(choice.warning.is_none());
    }

    #[test]
    fn should_fall_back_silently_when_the_variable_is_blank() {
        // Arrange
        let variable = Ok("  ".to_owned());

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(choice.filter.to_string(), normalized(DEFAULT_FILTER));
        assert!(choice.warning.is_none());
    }

    #[test]
    fn should_fall_back_with_a_warning_when_the_filter_is_invalid() {
        // Arrange
        let variable = Ok("nexus=pas_un_niveau".to_owned());

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(choice.filter.to_string(), normalized(DEFAULT_FILTER));
        assert!(choice.warning.is_some());
    }

    #[test]
    fn should_ignore_the_variable_when_reading_it_is_not_allowed() {
        // Arrange
        let allowed = false;

        // Act
        let variable = read_filter_variable(allowed);

        // Assert
        assert_eq!(variable, Err(VarError::NotPresent));
    }

    #[test]
    fn should_log_the_panic_message_when_it_may_be_revealed() {
        // Arrange
        let payload = Some("index hors limites");

        // Act
        let message = panic_message(payload, true);

        // Assert
        assert_eq!(message, "index hors limites");
    }

    #[test]
    fn should_mask_the_panic_message_when_it_may_not_be_revealed() {
        // Arrange
        let payload = Some("texte de l'utilisateur");

        // Act
        let message = panic_message(payload, false);

        // Assert
        assert_eq!(message, "message masqué en production");
    }

    #[test]
    fn should_describe_a_non_textual_panic_when_the_payload_has_no_text() {
        // Arrange
        let payload = None;

        // Act
        let message = panic_message(payload, true);

        // Assert
        assert_eq!(message, "message non textuel");
    }

    #[test]
    fn should_fall_back_with_a_warning_when_the_variable_is_not_unicode() {
        // Arrange
        let variable = Err(VarError::NotUnicode(std::ffi::OsString::new()));

        // Act
        let choice = choose_filter(variable);

        // Assert
        assert_eq!(choice.filter.to_string(), normalized(DEFAULT_FILTER));
        assert!(choice.warning.is_some());
    }
}
