use core::fmt;

use super::{bytes::equal, ParseStageStatusError};

const SUCCESS: &[u8] = b"success";
const PARTIAL_SUCCESS: &[u8] = b"partial_success";
const RETRY: &[u8] = b"retry";
const FAIL: &[u8] = b"fail";
const SKIPPED: &[u8] = b"skipped";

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
  /// Gets the stage status from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseStageStatusError::Empty`] for an empty string, and [`ParseStageStatusError::UnlistedName`] for a
  /// string that is not in the name table.
  pub const fn parse(text: &str) -> Result<Self, ParseStageStatusError> {
    Self::parse_bytes(text.as_bytes())
  }

  /// Parses the specification spelling from raw bytes. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseStageStatusError::Empty`] for an empty slice, and [`ParseStageStatusError::UnlistedName`] for
  /// bytes that are not in the name table.
  pub const fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseStageStatusError> {
    if bytes.is_empty() {
      return Err(ParseStageStatusError::Empty);
    }
    if equal(bytes, SUCCESS) {
      Ok(Self::Success)
    } else if equal(bytes, PARTIAL_SUCCESS) {
      Ok(Self::PartialSuccess)
    } else if equal(bytes, RETRY) {
      Ok(Self::Retry)
    } else if equal(bytes, FAIL) {
      Ok(Self::Fail)
    } else if equal(bytes, SKIPPED) {
      Ok(Self::Skipped)
    } else {
      Err(ParseStageStatusError::UnlistedName)
    }
  }

  /// Returns the canonical specification spelling as a byte slice.
  #[must_use]
  pub const fn as_bytes(self) -> &'static [u8] {
    match self {
      | Self::Success => SUCCESS,
      | Self::PartialSuccess => PARTIAL_SUCCESS,
      | Self::Retry => RETRY,
      | Self::Fail => FAIL,
      | Self::Skipped => SKIPPED,
    }
  }

  /// Returns the canonical specification spelling as a string slice.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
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
    f.write_str(self.as_str())
  }
}
// [impl->req~attractor-stage-status-names~2]
