//! Outcome of aggregating the merge-group review-thread jobs into `Check unresolved comments`.

/// Verdict for the `Check unresolved comments` commit status published on `merge_group.head_sha`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeGroupStatusVerdict {
  /// All three jobs (`merge-group-pr`, `merge-group-review`, `fix-commits`) succeeded.
  Success,
  /// `merge-group-pr` did not succeed.
  FailPrResolve,
  /// `merge-group-review` did not succeed.
  FailReview,
  /// `fix-commits` did not succeed.
  FailFixCommits,
}

impl MergeGroupStatusVerdict {
  /// Whether the published commit status state is `success`.
  #[must_use]
  pub const fn is_success(self) -> bool {
    matches!(self, Self::Success)
  }
}
