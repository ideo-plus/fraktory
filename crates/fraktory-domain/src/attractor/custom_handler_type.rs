use alloc::string::String;
use core::fmt;

use super::{BuiltInHandlerType, ParseBuiltInHandlerTypeError, ParseCustomHandlerTypeError};

/// A non-empty custom handler name that does not equal any built-in name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomHandlerType(String);

impl CustomHandlerType {
  /// Gets a custom handler name. The only restrictions are that it is not empty and does not equal a built-in name.
  ///
  /// # Errors
  ///
  /// Returns [`ParseCustomHandlerTypeError::Empty`] for an empty string, and
  /// [`ParseCustomHandlerTypeError::BuiltInName`] for a string that equals a built-in name.
  pub fn parse(text: &str) -> Result<Self, ParseCustomHandlerTypeError> {
    match BuiltInHandlerType::parse(text) {
      | Ok(built_in) => Err(ParseCustomHandlerTypeError::BuiltInName(built_in)),
      | Err(ParseBuiltInHandlerTypeError::Empty) => Err(ParseCustomHandlerTypeError::Empty),
      | Err(ParseBuiltInHandlerTypeError::UnlistedName) => Ok(Self(String::from(text))),
    }
  }
}

impl fmt::Display for CustomHandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}
// [impl->req~attractor-custom-handler-type~1]
