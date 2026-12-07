//! What has been observed about the pull request so far.

use super::{
  Activity, AutoMerge, CommitId, Enqueue, MergeQueue, PlainMerge, PullRequest, Reevaluation, RequiredChecks,
  ReviewThreads,
};

/// What has been observed about the pull request so far. `None` means not observed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observations {
  /// The pull request.
  pub pull_request: Option<PullRequest>,
  /// The local `HEAD`.
  pub local_head: Option<CommitId>,
  /// The required checks.
  pub required_checks: Option<RequiredChecks>,
  /// The review threads.
  pub review_threads: Option<ReviewThreads>,
  /// The re-evaluation run.
  pub reevaluation: Option<Reevaluation>,
  /// Comments and reviews made after the re-evaluation run was created.
  pub activity: Option<Activity>,
  /// Whether the base branch requires the merge queue.
  pub merge_queue: Option<MergeQueue>,
  /// What putting the pull request in the merge queue did.
  pub enqueue: Option<Enqueue>,
  /// What `gh pr merge --auto` did.
  pub auto_merge: Option<AutoMerge>,
  /// What the plain merge did.
  pub plain_merge: Option<PlainMerge>,
}

impl Observations {
  /// Nothing observed yet.
  pub const NONE: Self = Self {
    pull_request: None,
    local_head: None,
    required_checks: None,
    review_threads: None,
    reevaluation: None,
    activity: None,
    merge_queue: None,
    enqueue: None,
    auto_merge: None,
    plain_merge: None,
  };
}
