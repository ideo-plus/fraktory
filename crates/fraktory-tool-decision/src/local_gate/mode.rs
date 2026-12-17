//! Apalache parallelism for model verification and mutation testing.

mod parallelism;
pub use parallelism::{decide_apalache_jobs, DEFAULT_CI_APALACHE_JOBS, MAX_CI_APALACHE_JOBS};
