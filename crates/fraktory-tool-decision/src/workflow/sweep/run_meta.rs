//! Non-byte metadata for a candidate workflow run in the merge group sweep.

use super::BranchStatus;

/// Identifiers, timestamps, and branch observations for a candidate run evaluated by [`super::decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunMeta {
  /// The numeric ID of the candidate workflow run.
  pub run_id: u64,
  /// The numeric ID of the current sweep run (`GITHUB_RUN_ID`).
  pub own_run_id: u64,
  /// Creation timestamp of the candidate run in UTC seconds since epoch.
  pub created_at: u64,
  /// Creation timestamp of the current sweep run in UTC seconds since epoch.
  pub own_created_at: u64,
  /// Whether the current sweep run's own branch was present in the live queue ref listing.
  pub own_branch_live: bool,
  /// Existence observation for the candidate run's head branch.
  pub branch_status: BranchStatus,
}
