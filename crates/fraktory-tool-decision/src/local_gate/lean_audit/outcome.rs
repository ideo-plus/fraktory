//! Outcome of `lean-audit`.

/// Result of auditing axioms across Lean proof modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeanAuditOutcome {
  /// At least one theorem was checked and no forbidden axioms were found.
  Passed,
  /// Audit output could not be parsed cleanly (Fail Closed).
  RejectedParseError,
  /// Zero theorems were checked (Fail Closed).
  RejectedNoTheorems,
  /// `sorryAx` was detected.
  RejectedSorry,
  /// `Lean.ofReduceBool` or `Lean.trustCompiler` was detected.
  RejectedCompilerTrust,
  /// A hand-written or non-allowlisted custom axiom was detected.
  RejectedCustomAxiom,
}
