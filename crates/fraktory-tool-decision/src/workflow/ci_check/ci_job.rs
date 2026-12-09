//! Jobs defined in `.github/workflows/ci.yml`.

/// A job in `.github/workflows/ci.yml` that can be selected via `workflow_dispatch` `inputs.jobs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiJob {
  /// The `check` (`Rust and Quint`) job.
  Check,
  /// The `aislop` (`Aislop`) job.
  Aislop,
  /// The `lean` (`Lean proofs`) job.
  Lean,
  /// The `qnt-mutants` (`Quint model mutations`) job.
  QntMutants,
}
