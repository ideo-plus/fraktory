//! The decisions of `verification-weekly.yml`.
//!
//! - [`decide`]: whether a run goes on to the deep checks; a scheduled run goes on only when main moved since the
//!   previous scheduled run (`cargo xtask weekly-changes`, job `changes`).
//! - [`checker_ms`], [`explored_states`], [`explore_ms`], [`starts_checker`], and [`Durations::of`]: what the summary
//!   of the Veil check reads from its log, and how it splits the time (`cargo xtask veil-check`, job `veil`).
//! - [`failed`]: which jobs the issue of a failed scheduled run names (`cargo xtask weekly-issue`, job `report`).
//!
//! The reference model is `models/tooling/security_weekly.qnt`.

mod decide;
mod durations;
mod failed;
mod log;
mod reason;
mod step;

pub use decide::decide;
pub use durations::Durations;
pub use failed::failed;
pub use log::checker_ms;
pub use log::explore_ms;
pub use log::explored_states;
pub use log::last_number;
pub use log::starts_checker;
pub use reason::Reason;
pub use step::Step;
