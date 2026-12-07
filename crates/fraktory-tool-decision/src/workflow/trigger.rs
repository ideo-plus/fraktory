//! Whether a GitHub event makes a run of a workflow, and whether the run makes a job.
//!
//! GitHub makes a run when the workflow subscribes to the event ([`subscribed`]: the event is under `on:`, and its
//! `types` and `branches` list the action and the base branch). The run makes an entry job (a job without `needs:`)
//! when the job's `if:` is truthy. [`decide`] gives the [`Outcome`]: no run, a run whose entry jobs are all skipped,
//! or a run that makes a job.
//!
//! The `if:` expressions come as an arena of [`Node`]s that `cargo xtask workflow-triggers` parses: each node refers
//! only to nodes before it, and the leaves already hold the [`Value`] that the expression reads from the event. The
//! rules follow `scripts/test-workflow-triggers.mjs` before #83, not the full expression language of GitHub. The
//! reference model is `models/tooling/workflow.qnt`.

mod decide;
mod evaluate;
mod node;
mod outcome;
mod subscribed;
mod value;

pub use decide::decide;
pub use evaluate::evaluate;
pub use evaluate::Values;
pub use evaluate::CAPACITY;
pub use node::Node;
pub use outcome::Outcome;
pub use subscribed::subscribed;
pub use value::Value;
