//! State of GitHub issues referenced by a test ignore reason.

/// Aggregated state of the GitHub issues referenced by an `#[ignore = "..."]` reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueState {
  /// Every referenced issue is open.
  Open,
  /// At least one referenced issue is closed (and none are unknown).
  Closed,
  /// At least one referenced issue could not be fetched or does not exist (Fail Closed).
  Unknown,
}

impl IssueState {
  /// Combines two issue states for a reason that references multiple issues.
  ///
  /// `Unknown` dominates everything (Fail Closed); `Closed` dominates `Open`; `Open` is the identity.
  #[must_use]
  pub const fn combine(self, other: Self) -> Self {
    match (self, other) {
      | (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
      | (Self::Closed, _) | (_, Self::Closed) => Self::Closed,
      | (Self::Open, Self::Open) => Self::Open,
    }
  }
}
