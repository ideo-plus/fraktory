//! The decision of `cargo xtask veil-changes`: whether the job `Veil full-state check` of CI runs the Veil full-state
//! check (exhaustive state-space exploration within sample constants and reachable states, distinct from Lean kernel
//! proofs).
//!
//! [`VeilBaseSource::of`] picks the comparison base from the event (`pull_request` and `merge_group` only; `push`,
//! `workflow_dispatch`, and other events have no base and fail closed by running Veil). [`decide`] inspects the base
//! and observations, and [`relevant`] decides whether a changed path can affect `veil-check`.
//! The reference model is `models/tooling/workflow.qnt`.

mod base_source;
mod decide;
mod relevant;

pub use base_source::VeilBaseSource;
pub use decide::decide;
pub use relevant::any_relevant;
pub use relevant::relevant;
