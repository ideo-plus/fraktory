//! What reading the merge queue of the base found.

/// What reading the merge queue of the base branch of the pull request found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeQueue {
  /// The pull request or its merge queue could not be read.
  Unreadable,
  /// The base branch has no merge queue. The merge goes through `gh pr merge`.
  NotRequired,
  /// The base branch requires the merge queue, and the pull request is not in it.
  Required,
  /// The pull request is already in the merge queue.
  Queued,
}
