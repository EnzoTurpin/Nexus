//! Règles du clavier et de la souris (ADR-0023) : ce que NEXUS fait seul dans une tâche acceptée, ce qui
//! demande un accord de plus, et ce qu'il ne fait jamais. Au moindre doute, un accord.

mod rules;
mod words;

pub use rules::{
    ControlKey, KeyPress, Permission, Target, TargetKind, for_click, for_key, for_text,
};
