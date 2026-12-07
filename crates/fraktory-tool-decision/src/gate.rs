//! The decisions of `scripts/takt/gate.sh` (the check gates of the TAKT workflow `fraktory-domain-vo`).
//!
//! [`decide`] looks at what has been observed about one gate so far and either finishes with a [`Reason`] (whose
//! [`Outcome`] the gate prints) or names the next thing to observe ([`Need`]). [`TargetRule::any`] decides from the
//! changed files whether a gate has anything to check, [`StderrPlan`] keeps what the gate writes to standard error
//! within the limit of TAKT, [`TranslateDir`] reads the crates that `scripts/verify-lean.sh` translates to Lean, and
//! [`BaseChoice`] picks the base among the candidate refs. The reference model is `models/tooling/gate.qnt`.

mod base_choice;
mod bytes;
mod check;
mod decide;
mod failure_points;
mod gate_kind;
mod line_span;
mod need;
mod observations;
mod outcome;
mod reason;
mod run;
mod stderr_plan;
mod step;
mod target_rule;
mod translate_dir;

pub use base_choice::BaseChoice;
pub use base_choice::CANDIDATE_KINDS;
pub(crate) use bytes::holds_at;
pub(crate) use bytes::line_end;
pub use check::Check;
pub use decide::decide;
pub use failure_points::failure_points_at_change;
pub use gate_kind::GateKind;
pub use line_span::LineSpan;
pub use need::Need;
pub use observations::Observations;
pub use outcome::Outcome;
pub use reason::Reason;
pub use run::Run;
pub use stderr_plan::StderrPlan;
pub use stderr_plan::HEADER_LIMIT;
pub use stderr_plan::LINE_BYTES;
pub use stderr_plan::STDERR_LIMIT;
pub use stderr_plan::TAIL_LINES;
pub use step::Step;
pub use target_rule::TargetRule;
pub use translate_dir::TranslateDir;
