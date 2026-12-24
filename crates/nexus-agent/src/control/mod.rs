//! Clavier et souris (ADR-0023). Les règles disent ce que NEXUS fait seul dans une tâche acceptée, ce qui
//! demande un accord de plus, et ce qu'il ne fait jamais : au moindre doute, un accord. La tâche elle-même se
//! mène hors de la conversation, avec des images de la seule fenêtre choisie.

#[cfg(test)]
mod agree_tests;
mod browser;
#[cfg(test)]
mod browser_tests;
mod calls;
mod exchange;
mod gesture;
mod pilot;
mod rules;
#[cfg(test)]
mod rules_tests;
mod sites;
mod steps;
pub(crate) mod task;
#[cfg(test)]
mod task_tests;
#[cfg(test)]
mod test_scene;
#[cfg(test)]
pub(crate) mod test_window;
pub(crate) mod visit;
#[cfg(test)]
mod visit_tests;
mod words;

pub use pilot::{
    CallReason, MouseButton, NoWindows, PictureArea, PicturePoint, PilotError, PilotedWindow,
    WindowAct, WindowPilot,
};
pub use rules::{
    BrowserPart, ControlKey, KeyPress, Permission, Target, TargetKind, for_click, for_key,
    for_scroll, for_text,
};
pub use sites::site_name;
