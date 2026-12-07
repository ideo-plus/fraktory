//! What putting the pull request in the merge queue did.

/// What `enqueuePullRequest` pinned to the head did, confirmed by the state of the pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enqueue {
  /// The pull request is in the merge queue.
  Queued,
  /// GitHub refused to put the pull request in the merge queue, and it is not in the queue.
  Rejected,
  /// GitHub accepted the request, but the pull request is not in the merge queue.
  Unconfirmed,
}
