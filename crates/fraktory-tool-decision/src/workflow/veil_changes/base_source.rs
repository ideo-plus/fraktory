//! Where the base of the Veil change comparison comes from.

use crate::workflow::equal;

/// Where the base of the comparison comes from for `cargo xtask veil-changes`.
///
/// Only `pull_request` and `merge_group` compare against a base commit. `push`, `workflow_dispatch`, and any other
/// event return `None` so the Veil full-state check always runs (fail closed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VeilBaseSource {
  /// `pull_request`: the base commit of the pull request.
  PullRequest,
  /// `merge_group`: the base commit of the merge group.
  MergeGroup,
  /// `push`, `workflow_dispatch`, or any other event: no base comparison, so Veil always runs.
  None,
}

impl VeilBaseSource {
  /// Picks the comparison base source from the GitHub Actions event name.
  #[must_use]
  pub const fn of(event: &[u8]) -> Self {
    if equal(event, b"pull_request") {
      Self::PullRequest
    } else if equal(event, b"merge_group") {
      Self::MergeGroup
    } else {
      Self::None
    }
  }
}
