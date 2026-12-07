//! The decision of `cargo xtask lean-changes`: whether the job `Lean proofs` of CI runs the Lean checks.
//!
//! [`BaseSource::of`] picks the base of the comparison from the event. [`decide`] looks at the base and what has been
//! observed so far, and either finishes with a [`Reason`] (whose [`Reason::runs`] the command writes) or names the
//! next thing to observe ([`Need`]). [`relevant`] decides whether a changed path is one the Lean checks depend on.
//! The reference model is `models/tooling/workflow.qnt`.

mod base_source;
mod decide;
mod need;
mod observations;
mod reason;
mod relevant;
mod step;

pub use base_source::BaseSource;
pub use decide::decide;
pub use need::Need;
pub use observations::Observations;
pub use reason::Reason;
pub use relevant::any_relevant;
pub use relevant::relevant;
pub use step::Step;
