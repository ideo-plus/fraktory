use core::fmt;

use super::ParseFidelityModeError;

/// How faithfully the context is passed to the next stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FidelityMode {
  /// `full`.
  Full,
  /// `truncate`.
  Truncate,
  /// `compact`.
  Compact,
  /// `summary:low`.
  SummaryLow,
  /// `summary:medium`.
  SummaryMedium,
  /// `summary:high`.
  SummaryHigh,
}

impl FidelityMode {
  const ALL: [Self; 6] =
    [Self::Full, Self::Truncate, Self::Compact, Self::SummaryLow, Self::SummaryMedium, Self::SummaryHigh];

  /// Gets the fidelity mode from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseFidelityModeError::Empty`] for an empty string, and [`ParseFidelityModeError::UnlistedName`] for a
  /// string that is not in the name table.
  pub fn parse(text: &str) -> Result<Self, ParseFidelityModeError> {
    if text.is_empty() {
      return Err(ParseFidelityModeError::Empty);
    }
    Self::ALL.into_iter().find(|mode| mode.name() == text).ok_or(ParseFidelityModeError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Full => "full",
      | Self::Truncate => "truncate",
      | Self::Compact => "compact",
      | Self::SummaryLow => "summary:low",
      | Self::SummaryMedium => "summary:medium",
      | Self::SummaryHigh => "summary:high",
    }
  }
}

impl fmt::Display for FidelityMode {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
// [impl->req~attractor-fidelity-mode-names~1]
