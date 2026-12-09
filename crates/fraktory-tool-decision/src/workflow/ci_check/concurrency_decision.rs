//! Concurrency group and cancellation decision for a workflow run.

use super::ConcurrencyGroupKind;

/// Result of evaluating a workflow's `concurrency` policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConcurrencyDecision {
  /// Which concurrency group the run joins.
  pub group: ConcurrencyGroupKind,
  /// Whether `cancel-in-progress` evaluates to `true`.
  pub cancel_in_progress: bool,
}

impl ConcurrencyDecision {
  /// Constructs a concurrency decision.
  #[must_use]
  pub const fn new(group: ConcurrencyGroupKind, cancel_in_progress: bool) -> Self {
    Self { group, cancel_in_progress }
  }
}
