use core::fmt;

use super::{bytes::equal, ParseReasoningEffortError};

const LOW: &[u8] = b"low";
const MEDIUM: &[u8] = b"medium";
const HIGH: &[u8] = b"high";

/// How much reasoning to ask of the LLM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningEffort {
  /// `low`.
  Low,
  /// `medium`.
  Medium,
  /// `high`.
  High,
}

impl ReasoningEffort {
  /// Gets the reasoning effort from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseReasoningEffortError::Empty`] for an empty string, and
  /// [`ParseReasoningEffortError::UnlistedName`] for a string that is not in the name table.
  pub const fn parse(text: &str) -> Result<Self, ParseReasoningEffortError> {
    Self::parse_bytes(text.as_bytes())
  }

  /// Parses the specification spelling from raw bytes. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseReasoningEffortError::Empty`] for an empty slice, and
  /// [`ParseReasoningEffortError::UnlistedName`] for bytes that are not in the name table.
  pub const fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseReasoningEffortError> {
    if bytes.is_empty() {
      return Err(ParseReasoningEffortError::Empty);
    }
    if equal(bytes, LOW) {
      Ok(Self::Low)
    } else if equal(bytes, MEDIUM) {
      Ok(Self::Medium)
    } else if equal(bytes, HIGH) {
      Ok(Self::High)
    } else {
      Err(ParseReasoningEffortError::UnlistedName)
    }
  }

  /// Returns the canonical specification spelling as a byte slice.
  #[must_use]
  pub const fn as_bytes(self) -> &'static [u8] {
    match self {
      | Self::Low => LOW,
      | Self::Medium => MEDIUM,
      | Self::High => HIGH,
    }
  }

  /// Returns the canonical specification spelling as a string slice.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
    match self {
      | Self::Low => "low",
      | Self::Medium => "medium",
      | Self::High => "high",
    }
  }
}

impl fmt::Display for ReasoningEffort {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}
// [impl->req~attractor-reasoning-effort-names~2]
