//! Result of bug PR triage.

/// Decision returned by [`super::decide_triage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriageDecision {
  /// Proceed to full shift-left and MBT evidence judgment.
  Judge,
  /// Fast-path skip because the PR is not a bug PR targeting the default branch.
  SkipNonBug,
  /// Skip because the PR was created before the `--since` cutoff.
  SkipGrandfathered,
  /// Safe skip because the triggering event is not evaluated by `bug-pr-mbt`.
  SkipUnsupportedEvent,
  /// Fail Closed because `--since` or `created_at` is not a valid RFC3339 UTC timestamp.
  FailInvalidTimestamp,
  /// Fail Closed because GitHub metadata could not be read completely.
  FailApiError,
}

impl TriageDecision {
  /// Whether full shift-left judgment must run.
  #[must_use]
  pub const fn should_judge(self) -> bool {
    matches!(self, Self::Judge)
  }

  /// Whether triage itself ends cleanly with exit code 0 (skipping full judgment).
  #[must_use]
  pub const fn exits_cleanly(self) -> bool {
    matches!(self, Self::SkipNonBug | Self::SkipGrandfathered | Self::SkipUnsupportedEvent)
  }
}
