//! The decision of `cargo xtask trivy-summary`: which findings of a Trivy report count, how many there are of each
//! rule ID, and whether the step fails (`security.yml`, step `Summarize findings`).
//!
//! The command reads the JSON report and gives each rule ID a number; [`Finding`] carries the number.
//! [`Finding::counted`] decides whether a finding counts, [`occurrences`] counts the findings of one ID, and [`decide`]
//! gives the [`Verdict`]. The reference model is `models/tooling/security_weekly.qnt`.

mod decide;
mod finding;
mod occurrences;
mod section;
mod verdict;

pub use decide::any_counted;
pub use decide::decide;
pub use finding::Finding;
pub use occurrences::occurrences;
pub use section::Section;
pub use verdict::Verdict;
