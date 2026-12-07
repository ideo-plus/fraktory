//! The decisions of the GitHub Actions workflows of the repository (`.github/workflows/`).
//!
//! - [`trigger`]: whether an event makes a run of a workflow and a job (`cargo xtask workflow-triggers`).
//! - [`test_merge`] and [`merge_group_head`]: whether the checkout of CI is the commit that the event names
//!   (`cargo xtask ci-checkout`).
//! - [`lean_changes`]: whether CI runs the Lean checks (`cargo xtask lean-changes`).
//! - [`all_succeeded`]: whether the required check `Fraktory CI Gate` passes (`cargo xtask ci-gate`).
//! - [`queue_pr_number`] and [`succeeded`]: the pull request of a merge group, and the state of `Check unresolved
//!   comments` on it (`cargo xtask merge-group-pr` and `cargo xtask merge-group-status`).
//!
//! The reference model is `models/tooling/workflow.qnt`.

pub mod lean_changes;
pub mod trigger;

mod bytes;
mod checkout;
mod queue_ref;
mod required;

pub use bytes::equal;
pub use checkout::merge_group_head;
pub use checkout::test_merge;
pub use queue_ref::queue_pr_number;
pub use required::all_succeeded;
pub use required::succeeded;
