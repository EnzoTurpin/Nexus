//! Règles métier pures de NEXUS.
//!
//! Cette crate ne fait aucune entrée-sortie : ses règles se testent en quelques millisecondes,
//! sans réseau, disque ni Windows.

pub mod clock;

pub use clock::{Clock, FixedClock, SystemClock};
