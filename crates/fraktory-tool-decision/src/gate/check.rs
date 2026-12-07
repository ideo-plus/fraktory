//! The check commands that a gate runs.

/// A check command that a gate runs and reads by its exit code. The gate writes its output to the log of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
  /// `mise exec -- cargo test --workspace --locked --no-fail-fast` (the red gate).
  RedTests,
  /// `cargo fmt --all --check`.
  Fmt,
  /// `cargo clippy --workspace --all-targets --locked -- -D warnings`.
  Clippy,
  /// `mise exec -- cargo test --workspace --locked`.
  Tests,
  /// `mise run verify-model`.
  VerifyModel,
  /// `mise run test-model`.
  TestModel,
  /// `mise run mutate-model`.
  MutateModel,
  /// `mise run verify-lean`.
  VerifyLean,
}
