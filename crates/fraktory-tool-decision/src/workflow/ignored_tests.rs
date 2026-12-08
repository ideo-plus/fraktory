//! The decision of `cargo xtask check-ignored-tests`: whether every `#[ignore]` test attribute carries a valid
//! reason and whether `docs/ignored-tests-allowlist.tsv` has no stale entries (`.github/workflows/ignored-tests.yml`).
//!
//! The reference model is `models/tooling/workflow.qnt`.

mod audit_verdict;
mod decide;
mod entry_input;
mod entry_verdict;
mod issue_state;

pub use audit_verdict::AuditVerdict;
pub use decide::decide_audit;
pub use decide::decide_entry;
pub use entry_input::EntryInput;
pub use entry_verdict::EntryVerdict;
pub use issue_state::IssueState;
