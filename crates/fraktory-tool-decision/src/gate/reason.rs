//! Why the decision finished.

use super::Outcome;

/// Why [`super::decide`] finished. Each reason has exactly one [`Outcome`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
  /// red: no Rust or Quint file changed, so no test was written.
  NoTestChange,
  /// red: the tests passed before the implementation, so they may check nothing.
  PassedBeforeImplementation,
  /// red: the tests failed, but no failure points at a changed file.
  FailureUnrelatedToChange,
  /// red: a changed test failed.
  Red,
  /// rust: `cargo fmt` would change a file.
  FormattingDiffers,
  /// rust: clippy reported a warning.
  ClippyWarned,
  /// rust: a test failed.
  TestsFailed,
  /// rust: fmt, clippy, and the tests passed.
  RustPassed,
  /// quint: no Rust or Quint file changed.
  NoRustOrQuintChange,
  /// quint: the type check or an invariant of the Quint model failed.
  ModelCheckFailed,
  /// quint: the model-based test of the Quint model against Rust failed.
  ModelConformanceFailed,
  /// quint: the model check and the model-based test passed.
  QuintPassed,
  /// qnt-mutants: no `.qnt` file changed.
  NoQntChange,
  /// qnt-mutants: a `.qnt` file changed, but `mise.toml` has no task `mutate-model`.
  MutateModelTaskMissing,
  /// qnt-mutants: a mutant of a `.qnt` file was not rejected by the declared invariants and step.
  QntMutantSurvived,
  /// qnt-mutants: every mutant of the `.qnt` files was rejected.
  QntMutantsRejected,
  /// lean: nothing that the Lean checks cover changed.
  NoLeanChange,
  /// lean: the translation to Lean or a proof failed.
  LeanFailed,
  /// lean: the proofs passed.
  LeanPassed,
  /// mutants: no Rust source of a crate changed.
  NoProductionChange,
  /// mutants: the tests caught every mutant in the diff.
  AllMutantsCaught,
  /// mutants: nothing was missed, but a mutant timed out.
  MutantsTimedOut,
  /// mutants: the tests missed a mutant.
  MutantsMissed,
  /// mutants: the tests failed before any mutation.
  BaselineFailed,
  /// mutants: `cargo-mutants` ended with another exit code.
  MutantsExited(u32),
}

impl Reason {
  /// The result word for this reason.
  #[must_use]
  pub const fn outcome(self) -> Outcome {
    match self {
      | Self::Red
      | Self::RustPassed
      | Self::QuintPassed
      | Self::QntMutantsRejected
      | Self::LeanPassed
      | Self::AllMutantsCaught => Outcome::Success,
      | Self::MutantsTimedOut => Outcome::PartialSuccess,
      | Self::NoTestChange | Self::PassedBeforeImplementation | Self::FailureUnrelatedToChange => Outcome::Retry,
      | Self::FormattingDiffers
      | Self::ClippyWarned
      | Self::TestsFailed
      | Self::ModelCheckFailed
      | Self::ModelConformanceFailed
      | Self::MutateModelTaskMissing
      | Self::QntMutantSurvived
      | Self::LeanFailed
      | Self::MutantsMissed
      | Self::BaselineFailed
      | Self::MutantsExited(_) => Outcome::Fail,
      | Self::NoRustOrQuintChange | Self::NoQntChange | Self::NoLeanChange | Self::NoProductionChange => {
        Outcome::Skipped
      },
    }
  }
}
