//! What a plain merge pinned to the head did.

/// What `gh pr merge --squash --match-head-commit <head>` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlainMerge {
  /// The merge was refused.
  Rejected,
  /// The merge command succeeded, but the pull request is not `MERGED` afterwards.
  Unconfirmed,
  /// The pull request is `MERGED`.
  Merged,
}
