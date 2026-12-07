//! The gates of `gate.sh`.

use super::TargetRule;

/// A gate of `gate.sh`, named by its first argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
  /// `red`: the tests written before the implementation fail, at the changed files.
  Red,
  /// `rust`: `cargo fmt --check`, clippy, and the tests pass.
  Rust,
  /// `quint`: the Quint model checks and the model-based tests pass.
  Quint,
  /// `qnt-mutants`: every mutant of the `.qnt` files is rejected.
  QntMutants,
  /// `lean`: the translation to Lean and the proofs pass.
  Lean,
  /// `mutants`: the tests catch every mutant that `cargo-mutants` makes in the diff.
  Mutants,
}

impl GateKind {
  /// The rule that picks the changed files this gate checks. [`GateKind::Rust`] checks the whole workspace and has
  /// no rule.
  #[must_use]
  pub const fn target_rule(self) -> Option<TargetRule> {
    match self {
      | Self::Red | Self::Quint => Some(TargetRule::RustOrQuint),
      | Self::Rust => None,
      | Self::QntMutants => Some(TargetRule::Qnt),
      | Self::Lean => Some(TargetRule::VerifiedByLean),
      | Self::Mutants => Some(TargetRule::ProductionRust),
    }
  }
}
