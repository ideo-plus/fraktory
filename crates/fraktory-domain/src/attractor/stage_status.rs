use core::fmt;

use super::ParseStageStatusError;

/// The outcome status of a stage run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
  /// `success`.
  Success,
  /// `partial_success`.
  PartialSuccess,
  /// `retry`.
  Retry,
  /// `fail`.
  Fail,
  /// `skipped`.
  Skipped,
}

impl StageStatus {
  const ALL: [Self; 5] = [Self::Success, Self::PartialSuccess, Self::Retry, Self::Fail, Self::Skipped];

  /// Gets the stage status from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseStageStatusError::Empty`] for an empty string, and [`ParseStageStatusError::UnlistedName`] for a
  /// string that is not in the name table.
  pub fn parse(text: &str) -> Result<Self, ParseStageStatusError> {
    if text.is_empty() {
      return Err(ParseStageStatusError::Empty);
    }
    Self::ALL.into_iter().find(|status| status.name() == text).ok_or(ParseStageStatusError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Success => "success",
      | Self::PartialSuccess => "partial_success",
      | Self::Retry => "retry",
      | Self::Fail => "fail",
      | Self::Skipped => "skipped",
    }
  }
}

impl fmt::Display for StageStatus {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
// [impl->req~attractor-stage-status-names~1]
