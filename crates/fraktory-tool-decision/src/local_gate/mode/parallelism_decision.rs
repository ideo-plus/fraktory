//! Decision on how many Apalache jobs to run in parallel.

use super::RejectReason;

/// Fail-closed parallelism decision for Apalache (`verify-model`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelismDecision {
  /// Run with the decided number of jobs (`1` locally; `1..=3` in genuine GitHub Actions).
  Jobs(u8),
  /// Fail-closed refusal (exit code 2).
  Reject(RejectReason),
}
