//! The decisions of the GitHub Actions workflows of the repository (`.github/workflows/`).
//!
//! - [`trigger`]: whether an event makes a run of a workflow and a job (`cargo xtask workflow-triggers`).
//! - [`test_merge`], [`merge_group_head`], and [`merge_group_first_parent`]: whether the checkout of CI is the commit
//!   that the event names, and [`pull_request_base`]: which commit the checks of a pull request compare with
//!   (`cargo xtask ci-checkout`).
//! - [`ci_check`]: CI concurrency policy, `workflow_dispatch` job selection, `syn-check` suppression/base guard, and
//!   80% time-margin warning (`cargo xtask syn-check-guard` and `cargo xtask ci-time-margin`).
//! - [`lean_changes`]: whether CI runs the Lean checks (`cargo xtask lean-changes`).
//! - [`veil_changes`]: whether CI runs the Veil full-state check within sample constants and reachable states
//!   (`cargo xtask veil-changes`).
//! - [`all_succeeded`]: whether the required check `Fraktory CI Gate` passes (`cargo xtask ci-gate`).
//! - [`queue_pr_number`] and [`succeeded`]: the pull request of a merge group, and the state of `Check unresolved
//!   comments` on it (`cargo xtask merge-group-pr` and `cargo xtask merge-group-status`).
//! - [`sweep`]: whether an unfinished merge group run belongs to a deleted branch and may be cancelled
//!   (`cargo xtask merge-group-sweep`).
//! - [`ignored_tests`]: whether every `#[ignore]` test attribute has a valid reason and no allowlist entry is stale
//!   (`cargo xtask check-ignored-tests`).
//! - [`requirements_trace_daily`]: how daily requirements traceability checks manage automated GitHub issues
//!   (`cargo xtask requirements-trace-daily`).
//! - [`bug_pr_mbt`]: bug PR triage, closing issue reference extraction, and shift-left validation
//!   (`cargo xtask bug-pr-mbt`).
//! - [`thread_fix_commits`]: resolved-thread fix-commit verification and merge-group status aggregation
//!   (`cargo xtask check-thread-fix-commits` and `cargo xtask merge-group-status`).
//! - [`trivy`]: the summary of the Trivy scans of `security.yml` (`cargo xtask trivy-summary`).
//! - [`weekly`]: whether `verification-weekly.yml` goes on, the summary of its Veil check, and the issue of a failed
//!   scheduled run (`cargo xtask weekly-changes`, `cargo xtask veil-check`, `cargo xtask weekly-issue`).
//!
//! The reference model is `models/tooling/workflow.qnt`, `models/tooling/bug_pr_mbt.qnt` for [`bug_pr_mbt`],
//! `models/tooling/thread_fix_commits.qnt` for [`thread_fix_commits`], and `models/tooling/security_weekly.qnt` for
//! [`trivy`] and [`weekly`].

pub mod bug_pr_mbt;
pub mod ci_check;
pub mod ignored_tests;
pub mod lean_changes;
pub mod requirements_trace_daily;
pub mod sweep;
pub mod thread_fix_commits;
pub mod trigger;
pub mod trivy;
pub mod veil_changes;
pub mod weekly;

mod bytes;
mod checkout;
mod pull_request_base;
mod queue_ref;
mod required;

pub use bytes::equal;
pub use checkout::merge_group_first_parent;
pub use checkout::merge_group_head;
pub use checkout::pull_request_base;
pub use checkout::test_merge;
pub use pull_request_base::PullRequestBase;
pub use queue_ref::queue_pr_number;
pub use required::all_succeeded;
pub use required::succeeded;
