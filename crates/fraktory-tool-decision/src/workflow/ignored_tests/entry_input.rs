//! Input for deciding whether a single ignored test attribute is permitted.

use super::IssueState;

/// Attributes of a single `#[ignore]` occurrence evaluated by [`super::decide_entry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryInput {
  /// Whether the `#[ignore]` attribute carries a non-empty reason string.
  pub has_reason: bool,
  /// Whether the reason references at least one `#<N>` issue number.
  pub has_issue_ref: bool,
  /// Aggregated GitHub state of the referenced issues (ignored when `has_issue_ref` is false).
  pub issue_state: IssueState,
  /// Whether `(path, test_name, reason)` matches an entry in `docs/ignored-tests-allowlist.tsv`.
  pub allowlisted: bool,
}

impl EntryInput {
  /// Constructs an [`EntryInput`] from its four decision fields.
  #[must_use]
  pub const fn new(has_reason: bool, has_issue_ref: bool, issue_state: IssueState, allowlisted: bool) -> Self {
    Self { has_reason, has_issue_ref, issue_state, allowlisted }
  }
}
