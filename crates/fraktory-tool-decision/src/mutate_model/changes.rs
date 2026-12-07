//! The decision of `cargo xtask mutate-model-changes`: whether CI runs the mutation testing of the `.qnt` models.
//!
//! [`decide`] looks at the event, the base, and what has been observed so far, and either finishes with a [`Reason`]
//! (whose [`Reason::runs`] the command prints) or names the next thing to observe ([`Need`]). [`relevant`] decides
//! whether a changed path is one the mutation testing depends on. The reference model is
//! `models/tooling/mutate_model.qnt`.

mod decide;
mod need;
mod observations;
mod reason;
mod relevant;
mod step;

pub use decide::decide;
pub(crate) use decide::names_commit;
pub use need::Need;
pub use observations::Observations;
pub use reason::Reason;
pub use relevant::any_relevant;
pub(crate) use relevant::path_end;
pub use relevant::relevant;
pub(crate) use relevant::under;
pub use step::Step;
