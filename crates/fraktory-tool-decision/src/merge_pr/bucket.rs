//! The bucket of one run of a check.

/// The bucket that `gh pr checks` reports for one run of a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
  /// `pass`.
  Pass,
  /// `pending`.
  Pending,
  /// Any other bucket (`fail`, `cancel`, `skipping`, or an unknown one). It does not count as passed.
  Other,
}
