//! Appels à l'API Win32 (CLAUDE.md, addendum Rust) : seule crate de NEXUS où `unsafe` est permis.
//! Chaque bloc justifie sa validité, et l'interface publique est sûre.
#![allow(unsafe_code)]

mod apps;

pub use apps::{AppsError, ShellApp, ShellSource, installed_apps, open_app};
