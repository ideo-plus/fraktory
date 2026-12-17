//! Apalache parallelism for model verification and mutation testing.

/// Default number of parallel Apalache jobs in GitHub Actions.
pub const DEFAULT_CI_APALACHE_JOBS: u8 = 3;

/// Maximum number of parallel Apalache jobs in GitHub Actions.
pub const MAX_CI_APALACHE_JOBS: u8 = 3;

/// Local runs are serial. In GitHub Actions, zero selects the default.
#[must_use]
pub const fn decide_apalache_jobs(github_actions: bool, requested_jobs: u8) -> u8 {
  if !github_actions {
    1
  } else if requested_jobs == 0 {
    DEFAULT_CI_APALACHE_JOBS
  } else if requested_jobs > MAX_CI_APALACHE_JOBS {
    MAX_CI_APALACHE_JOBS
  } else {
    requested_jobs
  }
}
