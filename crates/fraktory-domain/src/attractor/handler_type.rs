use core::fmt;

use super::{BuiltInHandlerType, CustomHandlerType, ParseCustomHandlerTypeError, ParseHandlerTypeError};

/// The handler type of a node: built-in or custom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerType {
  /// A built-in handler that the specification defines.
  BuiltIn(BuiltInHandlerType),
  /// A custom handler whose name does not equal any built-in name.
  Custom(CustomHandlerType),
}

impl HandlerType {
  /// Classifies a handler name as `BuiltIn` when it is a built-in name, and as `Custom` otherwise.
  ///
  /// # Errors
  ///
  /// Returns [`ParseHandlerTypeError::Empty`] for an empty string.
  pub fn parse(text: &str) -> Result<Self, ParseHandlerTypeError> {
    match CustomHandlerType::parse(text) {
      | Ok(custom) => Ok(Self::Custom(custom)),
      | Err(ParseCustomHandlerTypeError::BuiltInName(built_in)) => Ok(Self::BuiltIn(built_in)),
      | Err(ParseCustomHandlerTypeError::Empty) => Err(ParseHandlerTypeError::Empty),
    }
  }
}

impl fmt::Display for HandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | Self::BuiltIn(built_in) => built_in.fmt(f),
      | Self::Custom(custom) => custom.fmt(f),
    }
  }
}
// [impl->req~attractor-handler-type-classification~1]
