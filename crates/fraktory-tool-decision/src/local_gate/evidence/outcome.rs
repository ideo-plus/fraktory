//! Final decision of the formal verification evidence check.

/// Outcome of the formal verification evidence check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceOutcome {
  /// No production Rust files changed and no invalid exemptions were declared.
  NotRequired,
  /// All changed production Rust files are covered by verification, allowlist, or valid exemptions.
  Passed,
  /// One or more Lean exemption declarations were invalid (including self-declared `aeneas-unsupported`).
  RejectedInvalidExemption,
  /// Production Rust files changed without verification coverage, allowlist entry, or valid exemption.
  RejectedUncovered,
}
