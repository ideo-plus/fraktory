//! The decision of `cargo xtask merge-group-sweep`: whether an unfinished workflow run belongs to a deleted merge
//! group branch and may be cancelled (`.github/workflows/merge-group-sweep.yml`).
//!
//! [`decide`] cancels only an unfinished `merge_group` run on a `gh-readonly-queue/` branch whose branch is confirmed
//! gone, that was created strictly before the current sweep run, and that is neither the current run nor on the
//! current run's branch. The reference model is `models/tooling/workflow.qnt`.

mod branch_status;
mod decide;
mod decision;
mod run_meta;

pub use branch_status::BranchStatus;
pub use decide::decide;
pub use decide::is_merge_group_event;
pub use decide::is_queue_branch;
pub use decide::is_unfinished_status;
pub use decision::Decision;
pub use run_meta::RunMeta;
