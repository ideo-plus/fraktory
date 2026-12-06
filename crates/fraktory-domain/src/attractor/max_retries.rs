use core::fmt;

use super::{
  decimal::{decimal_value, leading_digit_count},
  ParseMaxRetriesError,
};

/// The number of retries after the first attempt (u32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxRetries(u32);

impl MaxRetries {
  /// Creates the value from a number of retries.
  #[must_use]
  pub const fn new(value: u32) -> Self {
    Self(value)
  }

  /// Parses a decimal made of ASCII digits only. Accepts leading zeros (`007` is 7).
  ///
  /// # Errors
  ///
  /// Returns [`ParseMaxRetriesError::Empty`] for an empty string, [`ParseMaxRetriesError::NotDecimal`] when the input
  /// contains a non-digit character (a sign, a space, a decimal point, and so on), and
  /// [`ParseMaxRetriesError::Overflow`] when the value exceeds the u32 maximum.
  pub fn parse(text: &str) -> Result<Self, ParseMaxRetriesError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
      return Err(ParseMaxRetriesError::Empty);
    }
    if leading_digit_count(bytes) != bytes.len() {
      return Err(ParseMaxRetriesError::NotDecimal);
    }
    match decimal_value(bytes) {
      | Some(value) => u32::try_from(value).map(Self).map_err(|_| ParseMaxRetriesError::Overflow),
      | None => Err(ParseMaxRetriesError::Overflow),
    }
  }

  /// The total number of attempts, the first one included (retries + 1). Returns 4294967296 for u32::MAX and never
  /// overflows.
  #[must_use]
  pub fn total_attempts(self) -> u64 {
    u64::from(self.0) + 1
  }
}

impl fmt::Display for MaxRetries {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}
// [impl->req~attractor-max-retries-syntax~1]
// [impl->req~attractor-max-retries-total-attempts~1]
