//! Règles métier pures de NEXUS.
//!
//! Cette crate ne fait aucune entrée-sortie : ses règles se testent en quelques millisecondes,
//! sans réseau, disque ni Windows.

pub mod billing_month;
pub mod budget;
pub mod capability;
pub mod clock;
pub mod paris;
pub mod pin_format;
pub mod pin_lockout;
pub mod policy;
pub mod profile;
pub mod profile_id;
pub mod routine;
pub mod similar;
pub mod stored_code;

pub use billing_month::BillingMonth;
pub use budget::{BUDGET_ALERT_PERCENT, BudgetStatus, MicroUsd, budget_status};
pub use capability::{Capability, CapabilitySet};
pub use clock::{Clock, FixedClock, SystemClock};
pub use paris::{ParisTimeError, paris_instant, paris_time};
pub use pin_format::{PIN_MAX_DIGITS, PIN_MIN_DIGITS, PinFormatError, check_pin_format};
pub use pin_lockout::{
    PIN_BASE_DELAY, PIN_FREE_ATTEMPTS, PIN_MAX_DELAY, PinAttempt, PinFailures, pin_attempt,
    pin_lockout_delay,
};
pub use policy::{Autonomy, Decision, RiskLevel, decide};
pub use profile::{DisplayName, DisplayNameError, Profile};
pub use profile_id::{ProfileId, ProfileIdError};
pub use routine::RoutineSchedule;
pub use similar::{repeats, similar_groups};
pub use stored_code::UnknownCode;
