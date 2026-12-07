//! Why the decision finished.

use super::{ActivitySource, Outcome, RequiredCheck};

/// Why [`super::decide`] finished. Each reason has exactly one [`Outcome`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
  /// The pull request could not be read.
  PullRequestUnreadable,
  /// The pull request is closed or merged.
  PullRequestNotOpen,
  /// The head of the pull request differs from the local `HEAD`.
  HeadMismatch,
  /// A required check has not finished, or has not reported yet.
  CheckNotFinished(RequiredCheck),
  /// A required check did not pass.
  CheckFailed(RequiredCheck),
  /// There are more review threads than one page holds, so not all of them can be checked.
  TooManyReviewThreads,
  /// There is an unresolved review thread.
  UnresolvedReviewThreads,
  /// The re-evaluation run could not be dispatched.
  ReevaluationNotDispatched,
  /// The dispatched re-evaluation run could not be identified.
  ReevaluationRunUnidentified,
  /// The re-evaluation run could not be read.
  ReevaluationRunUnreadable,
  /// The re-evaluation run did not complete before the deadline.
  ReevaluationTimedOut,
  /// The re-evaluation run ended in `failure`: an unanswered comment, or a failed run.
  ReevaluationFailed,
  /// The re-evaluation run ended in a conclusion other than `success` and `failure`, such as `cancelled`.
  ReevaluationNotSuccessful,
  /// The creation time of the re-evaluation run could not be read.
  ReevaluationCreatedAtUnreadable,
  /// The comments or reviews made after the re-evaluation run could not be read.
  ActivityUnreadable(ActivitySource),
  /// A comment or review was made after the re-evaluation run was created. The next attempt re-evaluates.
  ActivityAfterReevaluation,
  /// `--dry-run`: every check before the merge passed, and nothing was merged.
  DryRunPassed,
  /// Whether the base branch requires the merge queue could not be read.
  MergeQueueUnreadable,
  /// The pull request is already in the merge queue.
  AlreadyInMergeQueue,
  /// GitHub refused to put the pull request in the merge queue.
  EnqueueRejected,
  /// GitHub accepted the request to put the pull request in the merge queue, but it is not in the queue.
  EnqueueUnconfirmed,
  /// `gh pr merge --auto` merged the pull request.
  MergedByAutoMerge,
  /// The pull request entered the merge queue.
  AddedToMergeQueue,
  /// `gh pr merge --auto` enabled auto-merge.
  AutoMergeEnabled,
  /// `gh pr merge --auto` succeeded, but neither a merge, the queue, nor auto-merge could be confirmed.
  AutoMergeUnconfirmed,
  /// The plain merge was refused.
  MergeRejected,
  /// The plain merge ran, but the pull request is not `MERGED`.
  MergeUnconfirmed,
  /// The plain merge merged the pull request.
  Merged,
}

impl Reason {
  /// The result word for this reason.
  #[must_use]
  pub const fn outcome(self) -> Outcome {
    match self {
      | Self::DryRunPassed | Self::MergedByAutoMerge | Self::Merged => Outcome::Success,
      | Self::AddedToMergeQueue | Self::AlreadyInMergeQueue | Self::AutoMergeEnabled => Outcome::PartialSuccess,
      | Self::CheckNotFinished(_)
      | Self::ReevaluationTimedOut
      | Self::ReevaluationNotSuccessful
      | Self::ActivityAfterReevaluation => Outcome::Retry,
      | Self::PullRequestUnreadable
      | Self::PullRequestNotOpen
      | Self::HeadMismatch
      | Self::CheckFailed(_)
      | Self::TooManyReviewThreads
      | Self::UnresolvedReviewThreads
      | Self::ReevaluationNotDispatched
      | Self::ReevaluationRunUnidentified
      | Self::ReevaluationRunUnreadable
      | Self::ReevaluationFailed
      | Self::ReevaluationCreatedAtUnreadable
      | Self::ActivityUnreadable(_)
      | Self::MergeQueueUnreadable
      | Self::EnqueueRejected
      | Self::EnqueueUnconfirmed
      | Self::AutoMergeUnconfirmed
      | Self::MergeRejected
      | Self::MergeUnconfirmed => Outcome::Fail,
    }
  }
}
