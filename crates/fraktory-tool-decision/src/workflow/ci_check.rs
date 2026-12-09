//! Pure decisions for CI check hardening (`.github/workflows/ci.yml` and `.github/workflows/main-pr-ci.yml`).
//!
//! - [`decide_main_pr_ci_concurrency`] and [`decide_ci_concurrency`]: concurrency group and `cancel-in-progress`
//!   policy, ensuring `merge_group` runs and `workflow_call` callers are never cancelled or interfered with.
//! - [`enqueue_push_main`] and [`finish_push_main`]: GitHub Actions 1-running + 1-pending queue semantics for
//!   `ci-push-main` (`cancel-in-progress: false`).
//! - [`should_run_ci_job`] and [`DispatchJobFilter::parse`]: job selection for `workflow_dispatch` `inputs.jobs`
//!   without disturbing `workflow_call` (`inputs.lean-only`), `push`, `pull_request`, or `merge_group`.
//! - [`decide_syn_check_base`], [`decide_syn_check_guard`], and [`has_syn_check_suppression`]: `syn-check:`
//!   suppression comment prohibition and 4-event base SHA resolution.
//! - [`elapsed_seconds`] and [`exceeds_time_margin`]: 80% timeout-margin warning calculation.
//!
//! The reference model is `models/tooling/workflow.qnt`.

mod ci_job;
mod concurrency_decision;
mod concurrency_group_kind;
mod decide;
mod dispatch_job_filter;
mod push_main_queue_state;
mod syn_check_base_plan;
mod syn_check_guard_verdict;

pub use ci_job::CiJob;
pub use concurrency_decision::ConcurrencyDecision;
pub use concurrency_group_kind::ConcurrencyGroupKind;
pub use decide::decide_ci_concurrency;
pub use decide::decide_main_pr_ci_concurrency;
pub use decide::decide_syn_check_base;
pub use decide::decide_syn_check_guard;
pub use decide::elapsed_seconds;
pub use decide::enqueue_push_main;
pub use decide::exceeds_time_margin;
pub use decide::finish_push_main;
pub use decide::has_syn_check_suppression;
pub use decide::should_run_ci_job;
pub use dispatch_job_filter::DispatchJobFilter;
pub use push_main_queue_state::PushMainQueueState;
pub use syn_check_base_plan::SynCheckBasePlan;
pub use syn_check_guard_verdict::SynCheckGuardVerdict;
