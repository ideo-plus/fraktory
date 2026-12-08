//! Fail-closed execution mode decisions for `cargo xtask check`.

mod decide;
mod execution_mode;
mod input;
mod parallelism;
mod parallelism_decision;
mod reject_reason;

pub use decide::decide;
pub use execution_mode::ExecutionMode;
pub use input::ModeInput;
pub use parallelism::{decide_apalache_jobs, DEFAULT_CI_APALACHE_JOBS, MAX_CI_APALACHE_JOBS};
pub use parallelism_decision::ParallelismDecision;
pub use reject_reason::RejectReason;
