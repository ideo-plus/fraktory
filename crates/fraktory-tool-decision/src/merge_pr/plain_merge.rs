//! What a plain merge pinned to the head did.

/// What `gh pr merge --squash --match-head-commit <head>` did, confirmed by the state of the pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlainMerge {
  /// The merge was refused.
  Rejected,
  /// The merge command succeeded, but the pull request is not `MERGED` afterwards.
  Unconfirmed,
  /// The pull request is `MERGED`.
  Merged,
  /// The pull request is in the merge queue. The merge has not finished yet.
  Queued,
}
