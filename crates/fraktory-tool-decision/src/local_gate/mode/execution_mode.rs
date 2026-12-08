//! Selected execution mode for `cargo xtask check`.

use super::RejectReason;

/// How `cargo xtask check` should execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
  /// Genuine GitHub Actions CI: run directly without `heavy-queue`.
  DirectCi,
  /// Phase 1 only, already inside Spark (`HQRC_LOCAL=1` without `heavy-queue`) or a `heavy-queue` slot.
  Phase1Direct,
  /// Phase 1 only, needs to enter a Mac `heavy-queue` ticket.
  Phase1HeavyQueue,
  /// Host orchestrator: run Phase 1 via `heavy-queue-remote-check`, then Phase 2-4 outside the slot.
  HostOrchestrateSpark,
  /// Host orchestrator: run Phase 1 via Mac `heavy-queue`, then Phase 2-4 outside the slot.
  HostOrchestrateLocal,
  /// Fail-closed refusal (exit code 2).
  Reject(RejectReason),
}
