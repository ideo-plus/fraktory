//! Input facts for bug PR triage.

use super::EventKind;
use crate::local_gate::evidence::SinceVerdict;

/// Pure input facts for deciding whether a pull request or merge group requires bug PR judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriageInput {
  /// GitHub Actions event kind.
  pub event: EventKind,
  /// Whether the pull request targets the repository's default branch.
  pub targets_default_branch: bool,
  /// Whether the pull request itself carries the `bug` label.
  pub has_bug_label: bool,
  /// Number of same-repository `bug`-labelled issues closed by the pull request.
  pub closed_bug_issue_count: u32,
  /// Whether the pull request body declares MBT or shift-left sections.
  pub has_mbt_or_shift_left_declaration: bool,
  /// Result of comparing the pull request's creation timestamp against `--since`.
  pub since_verdict: SinceVerdict,
  /// Whether reading metadata from GitHub failed or returned an incomplete page.
  pub api_failed: bool,
}

impl TriageInput {
  /// Creates a new [`TriageInput`] from its fields.
  #[must_use]
  pub const fn new(
    event: EventKind,
    targets_default_branch: bool,
    has_bug_label: bool,
    closed_bug_issue_count: u32,
    has_mbt_or_shift_left_declaration: bool,
    since_verdict: SinceVerdict,
    api_failed: bool,
  ) -> Self {
    Self {
      event,
      targets_default_branch,
      has_bug_label,
      closed_bug_issue_count,
      has_mbt_or_shift_left_declaration,
      since_verdict,
      api_failed,
    }
  }
}
