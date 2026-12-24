//! Appels à l'API Win32 (CLAUDE.md, addendum Rust) : seule crate de NEXUS où `unsafe` est permis.
//! Chaque bloc justifie sa validité, et l'interface publique est sûre.
#![allow(unsafe_code)]

mod apps;
mod com;
mod confined;
mod control;
mod files;
mod links;
mod recycle;
mod screen;
mod session;
mod window;

pub use apps::{AppsError, ShellApp, ShellSource, installed_apps, open_app};
pub use confined::{ConfinedError, Finished, Limits, run_confined};
pub use control::{
    BrowserPart, Button, ControlError, ControlledWindow, Element, ElementKind, Key, PictureFrame,
    PicturePart, Program, ScreenPoint, Stroke, UserWatch,
};
pub use files::{OpenedFile, hold_folder, move_without_replacing, open_alone, opened_file};
pub use links::{LinkError, open_link};
pub use recycle::{RecycleError, recycle};
pub use screen::{ScreenError, ScreenImage, capture_screen};
pub use session::is_away;
pub use window::show_without_focus;
