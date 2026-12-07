//! Why the decision finished.

/// Why [`super::decide`] finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
  /// The event is neither `pull_request` nor `merge_group`, so the mutation testing runs whatever changed.
  EventAlwaysRuns,
  /// There is no base to compare with (empty, all zeros, or not a commit), so the mutation testing runs.
  NoBase,
  /// A relevant path changed.
  Changed,
  /// No relevant path changed.
  Unchanged,
}

impl Reason {
  /// Whether CI runs the mutation testing.
  #[must_use]
  pub const fn runs(self) -> bool {
    !matches!(self, Self::Unchanged)
  }
}
