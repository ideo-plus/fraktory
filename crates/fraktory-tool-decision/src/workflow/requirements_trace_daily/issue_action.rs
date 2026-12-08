//! Issue management action for `requirements-trace-daily`.

/// Action to take after running the daily requirements traceability checks and inspecting open managed issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueAction {
  /// Both checks passed and no managed open issue exists; do not touch any issue.
  NoOp,
  /// At least one check failed and no managed open issue exists; open a new issue.
  OpenIssue,
  /// At least one check failed and a managed open issue exists; comment on it instead of opening a duplicate.
  UpdateIssue,
  /// Both checks passed and a managed open issue exists; close it with a recovery comment.
  CloseIssue,
  /// Querying GitHub failed; do not mutate any issue (Fail Closed).
  FailApiError,
}

impl IssueAction {
  /// Whether this action mutates a GitHub issue (open, comment, or close).
  #[must_use]
  pub const fn mutates_issue(self) -> bool {
    matches!(self, Self::OpenIssue | Self::UpdateIssue | Self::CloseIssue)
  }

  /// Whether the workflow run should exit cleanly (`0`) after completing this action.
  #[must_use]
  pub const fn exits_cleanly(self) -> bool {
    matches!(self, Self::NoOp | Self::CloseIssue)
  }
}
