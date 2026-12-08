//! Pure Fail-Closed execution mode selection.

use super::{ExecutionMode, ModeInput, RejectReason};

/// Decides how `cargo xtask check` should execute from the observed environment.
#[must_use]
pub const fn decide(input: &ModeInput) -> ExecutionMode {
  if input.github_actions {
    if !input.phase1_only && input.needs_formal_tools && !input.has_required_tools {
      return ExecutionMode::Reject(RejectReason::MissingFormalTools);
    }
    return ExecutionMode::DirectCi;
  }
  if input.ci_env_set {
    return ExecutionMode::Reject(RejectReason::SpoofedCi);
  }
  if input.guard_env_spoofed {
    return ExecutionMode::Reject(RejectReason::SpoofedGuardEnv);
  }
  if input.phase1_only {
    if input.heavy_queue_held {
      return ExecutionMode::Phase1Direct;
    }
    if input.hqrc_local && !input.has_heavy_queue {
      return ExecutionMode::Phase1Direct;
    }
    if input.has_heavy_queue {
      return ExecutionMode::Phase1HeavyQueue;
    }
    return ExecutionMode::Reject(RejectReason::MissingHeavyQueue);
  }
  if input.heavy_queue_held {
    return ExecutionMode::Reject(RejectReason::NestedHeavyQueue);
  }
  if !input.has_heavy_queue {
    return ExecutionMode::Reject(RejectReason::MissingHeavyQueue);
  }
  if input.needs_formal_tools && !input.has_required_tools {
    return ExecutionMode::Reject(RejectReason::MissingFormalTools);
  }
  if !input.hqrc_local && input.has_remote_check {
    return ExecutionMode::HostOrchestrateSpark;
  }
  ExecutionMode::HostOrchestrateLocal
}
