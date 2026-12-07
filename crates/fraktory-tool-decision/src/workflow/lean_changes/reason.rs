//! Why the decision finished.

/// Why [`super::decide`] finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
  /// There is no base to compare with (empty, all zeros, or not a commit), so the Lean checks run.
  NoBase,
  /// A relevant path changed.
  Changed,
  /// No relevant path changed.
  Unchanged,
}

impl Reason {
  /// Whether CI runs the Lean checks.
  #[must_use]
  pub const fn runs(self) -> bool {
    !matches!(self, Self::Unchanged)
  }
}
