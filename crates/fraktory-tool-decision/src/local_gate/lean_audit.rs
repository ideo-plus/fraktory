//! Axiom classification, allowlist policy, and verdict decisions for `lean-audit`.

mod axiom_kind;
mod classify;
mod decide;
mod input;
mod outcome;

pub use axiom_kind::AxiomKind;
pub use classify::{classify_axiom, is_axiom_allowed};
pub use decide::decide;
pub use input::LeanAuditInput;
pub use outcome::LeanAuditOutcome;
