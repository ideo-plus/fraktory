//! The decisions of `cargo xtask mutate-model` (the mutation testing of the `.qnt` models).
//!
//! A mutant counts as rejected only when [`judge`] finds that the violated invariants equal the declared ones and that
//! the model-based test diverged first at the declared action and item ([`Verdict::rejected`]). Counting every failure
//! as a rejection would count mutants that failed for another reason. [`Expectation::other_item`] makes a control
//! declaration for the self check, [`Occurrence::of`] checks that a replacement hits its source exactly once, and
//! [`MismatchAt::read`] reads the first divergence from the output of the test. The reference model is
//! `models/tooling/mutate_model.qnt`.
//!
//! [`changes`] decides whether CI runs the mutation testing at all (`cargo xtask mutate-model-changes`).

pub mod changes;

mod expectation;
mod item_at;
mod judge;
mod mbt;
mod mbt_verdict;
mod mismatch;
mod mismatch_at;
mod occurrence;
mod span;
mod verdict;

pub use expectation::Expectation;
pub use item_at::ItemAt;
pub use judge::judge;
pub use mbt::Mbt;
pub use mbt_verdict::MbtVerdict;
pub use mismatch::Mismatch;
pub use mismatch_at::MismatchAt;
pub use occurrence::Occurrence;
pub use span::Span;
pub use verdict::Verdict;
