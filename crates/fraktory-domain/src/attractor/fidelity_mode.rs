use core::fmt;

use super::{bytes::equal, ParseFidelityModeError};

const FULL: &[u8] = b"full";
const TRUNCATE: &[u8] = b"truncate";
const COMPACT: &[u8] = b"compact";
const SUMMARY_LOW: &[u8] = b"summary:low";
const SUMMARY_MEDIUM: &[u8] = b"summary:medium";
const SUMMARY_HIGH: &[u8] = b"summary:high";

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
  /// Gets the fidelity mode from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseFidelityModeError::Empty`] for an empty string, and [`ParseFidelityModeError::UnlistedName`] for a
  /// string that is not in the name table.
  pub const fn parse(text: &str) -> Result<Self, ParseFidelityModeError> {
    Self::parse_bytes(text.as_bytes())
  }

  /// Parses the specification spelling from raw bytes. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseFidelityModeError::Empty`] for an empty slice, and [`ParseFidelityModeError::UnlistedName`] for
  /// bytes that are not in the name table.
  pub const fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseFidelityModeError> {
    if bytes.is_empty() {
      return Err(ParseFidelityModeError::Empty);
    }
    if equal(bytes, FULL) {
      Ok(Self::Full)
    } else if equal(bytes, TRUNCATE) {
      Ok(Self::Truncate)
    } else if equal(bytes, COMPACT) {
      Ok(Self::Compact)
    } else if equal(bytes, SUMMARY_LOW) {
      Ok(Self::SummaryLow)
    } else if equal(bytes, SUMMARY_MEDIUM) {
      Ok(Self::SummaryMedium)
    } else if equal(bytes, SUMMARY_HIGH) {
      Ok(Self::SummaryHigh)
    } else {
      Err(ParseFidelityModeError::UnlistedName)
    }
  }

  /// Returns the canonical specification spelling as a byte slice.
  #[must_use]
  pub const fn as_bytes(self) -> &'static [u8] {
    match self {
      | Self::Full => FULL,
      | Self::Truncate => TRUNCATE,
      | Self::Compact => COMPACT,
      | Self::SummaryLow => SUMMARY_LOW,
      | Self::SummaryMedium => SUMMARY_MEDIUM,
      | Self::SummaryHigh => SUMMARY_HIGH,
    }
  }

  /// Returns the canonical specification spelling as a string slice.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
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
    f.write_str(self.as_str())
  }
}
// [impl->req~attractor-fidelity-mode-names~2]
