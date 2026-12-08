//! Pure Fail-Closed Apalache parallelism selection for `verify-model`.

use super::{ParallelismDecision, RejectReason};

/// Default number of parallel Apalache jobs in genuine GitHub Actions CI.
pub const DEFAULT_CI_APALACHE_JOBS: u8 = 3;

/// Maximum allowed number of parallel Apalache jobs in genuine GitHub Actions CI.
pub const MAX_CI_APALACHE_JOBS: u8 = 3;

/// Decides how many Apalache jobs may run concurrently.
///
/// Local machines (`github_actions == false`) never parallelize: spoofed `CI` or guard env
/// variables are rejected, and all valid local runs are pinned to `Jobs(1)`.
/// Genuine GitHub Actions (`github_actions == true`) defaults to `DEFAULT_CI_APALACHE_JOBS` when
/// `requested_jobs == 0` and otherwise clamps `requested_jobs` to `1..=MAX_CI_APALACHE_JOBS`.
#[must_use]
pub const fn decide_apalache_jobs(
  github_actions: bool,
  ci_env_set: bool,
  guard_env_spoofed: bool,
  requested_jobs: u8,
) -> ParallelismDecision {
  if !github_actions {
    if ci_env_set {
      return ParallelismDecision::Reject(RejectReason::SpoofedCi);
    }
    if guard_env_spoofed {
      return ParallelismDecision::Reject(RejectReason::SpoofedGuardEnv);
    }
    return ParallelismDecision::Jobs(1);
  }
  if requested_jobs == 0 {
    ParallelismDecision::Jobs(DEFAULT_CI_APALACHE_JOBS)
  } else if requested_jobs > MAX_CI_APALACHE_JOBS {
    ParallelismDecision::Jobs(MAX_CI_APALACHE_JOBS)
  } else {
    ParallelismDecision::Jobs(requested_jobs)
  }
}
