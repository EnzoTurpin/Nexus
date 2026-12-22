//! Appels à l'API Win32 (CLAUDE.md, addendum Rust) : seule crate de NEXUS où `unsafe` est permis.
//! Chaque bloc justifie sa validité, et l'interface publique est sûre.
#![allow(unsafe_code)]

mod apps;
mod com;
mod confined;
mod files;
mod recycle;

pub use apps::{AppsError, ShellApp, ShellSource, installed_apps, open_app};
pub use confined::{ConfinedError, Finished, Limits, run_confined};
pub use files::{OpenedFile, hold_folder, move_without_replacing, open_alone, opened_file};
pub use recycle::{RecycleError, recycle};
