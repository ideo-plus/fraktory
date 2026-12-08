//! Pure cancellation decision for stale merge group workflow runs.

use super::{BranchStatus, Decision, RunMeta};
use crate::{gate::holds_at, workflow::equal};

const MERGE_GROUP: &[u8] = b"merge_group";
const QUEUED: &[u8] = b"queued";
const IN_PROGRESS: &[u8] = b"in_progress";
const WAITING: &[u8] = b"waiting";
const PENDING: &[u8] = b"pending";
const REQUESTED: &[u8] = b"requested";
const QUEUE_PREFIX: &[u8] = b"gh-readonly-queue/";

/// Whether the triggering event name is `merge_group`.
#[must_use]
pub const fn is_merge_group_event(event: &[u8]) -> bool {
  equal(event, MERGE_GROUP)
}

/// Whether the workflow run status is one of the unfinished GitHub Actions states
/// (`queued`, `in_progress`, `waiting`, `pending`, or `requested`).
#[must_use]
pub const fn is_unfinished_status(status: &[u8]) -> bool {
  equal(status, QUEUED)
    || equal(status, IN_PROGRESS)
    || equal(status, WAITING)
    || equal(status, PENDING)
    || equal(status, REQUESTED)
}

/// Whether `head_branch` is a non-empty GitHub merge queue branch under `gh-readonly-queue/`.
#[must_use]
pub const fn is_queue_branch(head_branch: &[u8]) -> bool {
  head_branch.len() > QUEUE_PREFIX.len() && holds_at(head_branch, 0, QUEUE_PREFIX)
}

/// Decides whether to cancel a candidate workflow run.
///
/// Returns [`Decision::Cancel`] only when:
/// - the current sweep run's own branch is present in the live queue ref listing (`own_branch_live`),
/// - the candidate run's branch is confirmed [`BranchStatus::Gone`],
/// - the candidate is not the current sweep run (`run_id != own_run_id`),
/// - the candidate was created strictly before the current sweep run (`created_at < own_created_at`),
/// - the candidate's event is `merge_group`,
/// - the candidate's status is unfinished,
/// - the candidate's `head_branch` is a non-empty `gh-readonly-queue/` branch, and
/// - the candidate's `head_branch` differs from `own_head_branch`.
#[must_use]
pub const fn decide(
  meta: RunMeta,
  event: &[u8],
  status: &[u8],
  head_branch: &[u8],
  own_head_branch: &[u8],
) -> Decision {
  if !meta.own_branch_live {
    return Decision::Keep;
  }
  if !matches!(meta.branch_status, BranchStatus::Gone) {
    return Decision::Keep;
  }
  if meta.run_id == meta.own_run_id {
    return Decision::Keep;
  }
  if meta.created_at >= meta.own_created_at {
    return Decision::Keep;
  }
  if !is_merge_group_event(event) {
    return Decision::Keep;
  }
  if !is_unfinished_status(status) {
    return Decision::Keep;
  }
  if !is_queue_branch(head_branch) {
    return Decision::Keep;
  }
  if equal(head_branch, own_head_branch) {
    return Decision::Keep;
  }
  Decision::Cancel
}
