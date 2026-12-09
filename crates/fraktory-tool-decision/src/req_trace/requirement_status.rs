//! Lifecycle status of a requirement (`Approved` or `Draft`).

use super::bytes::equal;

/// Whether a requirement is implemented and must be covered (`Approved`) or still a draft (`Draft`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequirementStatus {
  /// Coverage is enforced and tags may point to it.
  Approved,
  /// Coverage is skipped and any tag pointing to it is a defect.
  Draft,
}

impl RequirementStatus {
  /// Whether `bytes` is the exact `Status:` value `"draft"`.
  #[must_use]
  pub const fn is_draft_value(bytes: &[u8]) -> bool {
    equal(bytes, b"draft")
  }
}
