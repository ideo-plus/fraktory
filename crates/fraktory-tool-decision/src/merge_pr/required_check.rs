//! The checks that must pass before a merge.

/// The checks that must pass before a merge, in the order they are looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequiredCheck {
  /// `Fraktory CI Gate`.
  CiGate,
  /// `Check unresolved comments`, the commit status of the `review-thread-resolution` workflow.
  UnresolvedComments,
}
