//! Pure decision for formal verification evidence checks.

use super::{EvidenceInput, EvidenceOutcome};

/// Decides whether formal verification evidence is satisfied for a diff.
#[must_use]
pub const fn decide(input: &EvidenceInput) -> EvidenceOutcome {
  if input.has_invalid_exemption {
    return EvidenceOutcome::RejectedInvalidExemption;
  }
  if !input.prod_rust_changed {
    return EvidenceOutcome::NotRequired;
  }
  if input.covered_by_verification || input.has_valid_exemption {
    return EvidenceOutcome::Passed;
  }
  EvidenceOutcome::RejectedUncovered
}
