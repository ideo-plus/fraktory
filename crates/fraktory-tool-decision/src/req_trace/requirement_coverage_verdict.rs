//! Verdict for whether an artifact type required by a requirement is covered.

/// Outcome of checking coverage for one `(requirement, artifact_type)` obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequirementCoverageVerdict {
  /// The obligation is satisfied (or not needed).
  Covered,
  /// The requirement is `Status: draft`, so coverage is not enforced.
  DraftSkipped,
  /// The approved requirement needs this artifact type and no valid tag covers it.
  Uncovered,
}

impl RequirementCoverageVerdict {
  /// Whether this verdict reports an uncovered-requirement defect.
  #[must_use]
  pub const fn is_defect(self) -> bool {
    matches!(self, Self::Uncovered)
  }
}
