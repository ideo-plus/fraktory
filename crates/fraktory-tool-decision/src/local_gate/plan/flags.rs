//! Which verification phases should run for a local gate invocation.

/// Planned verification phases for a local gate run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
  /// Phase 1: fast Rust checks (fmt, clippy, non-Quint workspace tests, scripts, syn-check).
  pub rust_fast: bool,
  /// Phase 2a: Quint typecheck (`check-model`) and reserved-keyword check.
  pub quint_check: bool,
  /// Phase 2b: model-based tests (`*_mbt`).
  pub mbt: bool,
  /// Phase 2c: Apalache bounded/inductive model checking (`verify-model`).
  pub quint_verify: bool,
  /// Phase 3a: `quint-lean check` and `verify-lean check-generated`.
  pub lean_check_generated: bool,
  /// Phase 3b: `lean-build` and `quint-lean itf`.
  pub lean_build: bool,
  /// Phase 4: Veil full-state check (`veil-check`).
  pub veil: bool,
  /// Formal evidence and Lean exemption check for changed production Rust files.
  pub formal_evidence: bool,
}

impl Plan {
  /// Whether any formal verification phase (Quint, MBT, Lean, or Veil) is planned.
  #[must_use]
  pub const fn needs_formal_tools(&self) -> bool {
    self.quint_check || self.mbt || self.quint_verify || self.lean_check_generated || self.lean_build || self.veil
  }
}
