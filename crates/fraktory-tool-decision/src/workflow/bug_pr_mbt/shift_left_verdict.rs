//! Per-issue shift-left verdict.

/// Outcome of validating the shift-left evidence for a single closed bug issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftLeftVerdict {
  /// Passed with a valid stage and concrete added-check evidence.
  PassWithCheck,
  /// Passed with a valid stage and a non-empty exemption reason.
  PassWithReason,
  /// Failed because the shift-left heading is missing from the PR body.
  FailMissingHeading,
  /// Failed because no stage line was provided for the issue.
  FailMissingStage,
  /// Failed because more than one stage line was provided for the issue.
  FailDuplicateStage,
  /// Failed because the stage value is not one of the allowed stages.
  FailInvalidStage,
  /// Failed because both an added-check entry and an exemption-reason entry were provided.
  FailConflictingCheckAndReason,
  /// Failed because neither an added-check entry nor an exemption-reason entry was provided.
  FailMissingCheckAndReason,
  /// Failed because the added-check entry lacks concrete diff-path or cross-issue evidence.
  FailInvalidCheckEvidence,
  /// Failed because the exemption-reason entry is blank or only a placeholder.
  FailInvalidReason,
}

impl ShiftLeftVerdict {
  /// Whether this verdict satisfies the shift-left requirement.
  #[must_use]
  pub const fn passes(self) -> bool {
    matches!(self, Self::PassWithCheck | Self::PassWithReason)
  }
}
