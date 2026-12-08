//! Cancellation decision for a candidate workflow run.

/// Whether the merge group sweep cancels a candidate workflow run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
  /// Cancel the workflow run because its merge group branch is confirmed gone.
  Cancel,
  /// Leave the workflow run running.
  Keep,
}

impl Decision {
  /// Whether this decision cancels the candidate run.
  #[must_use]
  pub const fn cancels(self) -> bool {
    matches!(self, Self::Cancel)
  }
}
