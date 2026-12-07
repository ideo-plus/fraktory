//! What the decision needs to observe next.

/// What [`super::decide`] needs to observe next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
  /// Whether the base names a commit (`git cat-file -e <base>^{commit}`).
  BaseIsCommit,
  /// Whether a path changed from the base to `HEAD` is relevant ([`super::any_relevant`] on `git diff`).
  RelevantChange,
}
