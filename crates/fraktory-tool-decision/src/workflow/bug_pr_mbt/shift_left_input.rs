//! Input facts for judging one closed bug issue's shift-left section.

/// Parsed shift-left evidence summary for a single closed bug issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftLeftInput {
  /// Whether the PR body contains the shift-left section heading.
  pub has_heading: bool,
  /// Number of stage lines present for this issue.
  pub stage_count: u32,
  /// Whether every present stage value is a valid [`super::ShiftLeftStage`].
  pub stage_valid: bool,
  /// Whether at least one added-check entry line is present for this issue.
  pub has_check_entry: bool,
  /// Whether every added-check entry names valid evidence (a file changed in the PR diff or another issue `#M`).
  pub check_has_evidence: bool,
  /// Whether at least one exemption-reason entry line is present for this issue.
  pub has_reason_entry: bool,
  /// Whether every exemption-reason entry has a non-empty reason (not blank or a placeholder).
  pub reason_valid: bool,
}

impl ShiftLeftInput {
  /// Creates a new [`ShiftLeftInput`] from its fields.
  #[must_use]
  pub const fn new(
    has_heading: bool,
    stage_count: u32,
    stage_valid: bool,
    has_check_entry: bool,
    check_has_evidence: bool,
    has_reason_entry: bool,
    reason_valid: bool,
  ) -> Self {
    Self { has_heading, stage_count, stage_valid, has_check_entry, check_has_evidence, has_reason_entry, reason_valid }
  }
}
