//! The next thing to observe.

use super::CommitId;

/// The next thing the caller has to observe and record in [`super::Observations`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
  /// Read the pull request (number, head, state).
  PullRequest,
  /// Read the local `HEAD`.
  LocalHead,
  /// Read the required checks.
  RequiredChecks,
  /// Count the review threads.
  ReviewThreads,
  /// Dispatch the re-evaluation run and wait for it.
  Reevaluation,
  /// Count the comments and reviews made after the re-evaluation run was created.
  ActivityAfterReevaluation,
  /// Read whether the base branch requires the merge queue, and whether the pull request is in it.
  MergeQueue,
  /// Put the pull request in the merge queue (`enqueuePullRequest`) pinned to the head, and read the state of the
  /// pull request.
  Enqueue {
    /// The commit to pin the request to (`expectedHeadOid`): the head of the pull request that was read.
    head: CommitId,
  },
  /// Run `gh pr merge --auto` pinned to the head and read the state of the pull request.
  AutoMerge {
    /// The commit to pin the merge to (`--match-head-commit`): the head of the pull request that was read.
    head: CommitId,
  },
  /// Run a plain merge pinned to the head and read the state of the pull request.
  PlainMerge {
    /// The commit to pin the merge to (`--match-head-commit`): the head of the pull request that was read.
    head: CommitId,
  },
}
