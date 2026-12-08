//! GitHub Actions event kind handled by `bug-pr-mbt`.

use crate::workflow::equal;

const PULL_REQUEST: &[u8] = b"pull_request";
const MERGE_GROUP: &[u8] = b"merge_group";
const WORKFLOW_DISPATCH: &[u8] = b"workflow_dispatch";

/// GitHub Actions event kind that triggered `bug-pr-mbt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
  /// Standard pull request event (`pull_request`).
  PullRequest,
  /// Merge queue validation event (`merge_group`).
  MergeGroup,
  /// Manual dispatch event (`workflow_dispatch`).
  WorkflowDispatch,
  /// Any other event name.
  Other,
}

impl EventKind {
  /// Parses a GitHub Actions `event_name` byte slice into an [`EventKind`].
  #[must_use]
  pub const fn parse(bytes: &[u8]) -> Self {
    if equal(bytes, PULL_REQUEST) {
      Self::PullRequest
    } else if equal(bytes, MERGE_GROUP) {
      Self::MergeGroup
    } else if equal(bytes, WORKFLOW_DISPATCH) {
      Self::WorkflowDispatch
    } else {
      Self::Other
    }
  }
}
