//! The states of the required checks.

use super::CheckState;

/// The states of the required checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredChecks {
  /// The state of `Fraktory CI Gate`.
  pub ci_gate: CheckState,
  /// The state of `Check unresolved comments`.
  pub unresolved_comments: CheckState,
}
