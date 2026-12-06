//! What reading the pull request found.

use super::CommitId;

/// What reading the pull request found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullRequest {
  /// The pull request could not be read (it does not exist, or `gh` failed).
  Unreadable,
  /// The pull request is open.
  Open {
    /// The head commit of the pull request. The merge is pinned to it.
    head: CommitId,
  },
  /// The pull request is closed or merged.
  NotOpen,
}
