//! Pure decision function for `lean-audit`.

use super::{LeanAuditInput, LeanAuditOutcome};

/// Decides whether the Lean axiom audit passed (Fail Closed on parse errors, zero theorems, or forbidden axioms).
#[must_use]
pub const fn decide(input: &LeanAuditInput) -> LeanAuditOutcome {
  if input.parse_error {
    return LeanAuditOutcome::RejectedParseError;
  }
  if input.checked_theorems == 0 {
    return LeanAuditOutcome::RejectedNoTheorems;
  }
  if input.sorry_count > 0 {
    return LeanAuditOutcome::RejectedSorry;
  }
  if input.compiler_trust_count > 0 {
    return LeanAuditOutcome::RejectedCompilerTrust;
  }
  if input.disallowed_custom_count > 0 {
    return LeanAuditOutcome::RejectedCustomAxiom;
  }
  LeanAuditOutcome::Passed
}
