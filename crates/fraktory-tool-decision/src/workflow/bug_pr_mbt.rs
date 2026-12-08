//! The decision of `cargo xtask bug-pr-mbt`: bug PR triage, closing issue reference extraction, and shift-left
//! evidence validation (`.github/workflows/bug-pr-mbt.yml`).
//!
//! The reference model is `models/tooling/bug_pr_mbt.qnt`.

mod bug_pr_outcome;
mod decide;
mod event_kind;
mod issue_ref;
mod issue_ref_match;
mod shift_left_input;
mod shift_left_stage;
mod shift_left_verdict;
mod triage_decision;
mod triage_input;

pub use bug_pr_outcome::BugPrOutcome;
pub use decide::decide_bug_pr;
pub use decide::decide_shift_left;
pub use decide::decide_triage;
pub use event_kind::EventKind;
pub use issue_ref::next_closing_issue_ref;
pub use issue_ref_match::IssueRefMatch;
pub use shift_left_input::ShiftLeftInput;
pub use shift_left_stage::ShiftLeftStage;
pub use shift_left_verdict::ShiftLeftVerdict;
pub use triage_decision::TriageDecision;
pub use triage_input::TriageInput;
