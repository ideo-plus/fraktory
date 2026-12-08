//! The decision of `cargo xtask requirements-trace-daily`: how daily requirements traceability checks manage
//! automated GitHub issues (`.github/workflows/requirements-trace-daily.yml`).
//!
//! The reference model is `models/tooling/workflow.qnt`.

mod daily_input;
mod decide;
mod issue_action;

pub use daily_input::DailyInput;
pub use decide::decide;
pub use decide::is_managed_issue;
pub use decide::MANAGED_ISSUE_MARKER;
pub use issue_action::IssueAction;
