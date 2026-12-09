use alloc::string::String;
use core::fmt;

use super::{BuiltInHandlerType, ParseBuiltInHandlerTypeError, ParseCustomHandlerTypeError};

/// A non-empty custom handler name that does not equal any built-in name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomHandlerType(String);

impl CustomHandlerType {
  /// Validates raw custom handler-name bytes without allocating.
  ///
  /// The only restrictions are that the slice is not empty and does not equal a built-in handler name.
  ///
  /// # Errors
  ///
  /// Returns [`ParseCustomHandlerTypeError::Empty`] for an empty slice, and
  /// [`ParseCustomHandlerTypeError::BuiltInName`] when the slice equals a built-in handler name.
  pub const fn check_bytes(bytes: &[u8]) -> Result<(), ParseCustomHandlerTypeError> {
    match BuiltInHandlerType::parse_bytes(bytes) {
      | Ok(built_in) => Err(ParseCustomHandlerTypeError::BuiltInName(built_in)),
      | Err(ParseBuiltInHandlerTypeError::Empty) => Err(ParseCustomHandlerTypeError::Empty),
      | Err(ParseBuiltInHandlerTypeError::UnlistedName) => Ok(()),
    }
  }

  /// Gets a custom handler name. The only restrictions are that it is not empty and does not equal a built-in name.
  ///
  /// # Errors
  ///
  /// Returns [`ParseCustomHandlerTypeError::Empty`] for an empty string, and
  /// [`ParseCustomHandlerTypeError::BuiltInName`] for a string that equals a built-in name.
  pub fn parse(text: &str) -> Result<Self, ParseCustomHandlerTypeError> {
    Self::check_bytes(text.as_bytes())?;
    Ok(Self(String::from(text)))
  }

  /// Returns the custom handler name as a string slice.
  #[must_use]
  pub fn as_str(&self) -> &str {
    &self.0
  }

  /// Returns the custom handler name as a byte slice.
  #[must_use]
  pub const fn as_bytes(&self) -> &[u8] {
    self.0.as_bytes()
  }
}

impl fmt::Display for CustomHandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}
// [impl->req~attractor-custom-handler-type~2]
