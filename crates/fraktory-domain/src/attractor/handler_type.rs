use core::fmt;

use super::{
  BuiltInHandlerType, CustomHandlerType, ParseBuiltInHandlerTypeError, ParseCustomHandlerTypeError,
  ParseHandlerTypeError, Shape,
};

/// The handler type of a node: built-in or custom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerType {
  /// A built-in handler that the specification defines.
  BuiltIn(BuiltInHandlerType),
  /// A custom handler whose name does not equal any built-in name.
  Custom(CustomHandlerType),
}

impl HandlerType {
  /// Classifies raw handler-name bytes as `Some(built_in)` when they match a built-in name, and as `None` when they
  /// are non-empty and should be treated as a custom handler name.
  ///
  /// # Errors
  ///
  /// Returns [`ParseHandlerTypeError::Empty`] for an empty slice.
  pub const fn classify_bytes(bytes: &[u8]) -> Result<Option<BuiltInHandlerType>, ParseHandlerTypeError> {
    match BuiltInHandlerType::parse_bytes(bytes) {
      | Ok(built_in) => Ok(Some(built_in)),
      | Err(ParseBuiltInHandlerTypeError::Empty) => Err(ParseHandlerTypeError::Empty),
      | Err(ParseBuiltInHandlerTypeError::UnlistedName) => Ok(None),
    }
  }

  /// Classifies a handler name as `BuiltIn` when it is a built-in name, and as `Custom` otherwise.
  ///
  /// # Errors
  ///
  /// Returns [`ParseHandlerTypeError::Empty`] for an empty string.
  pub fn parse(text: &str) -> Result<Self, ParseHandlerTypeError> {
    match Self::classify_bytes(text.as_bytes())? {
      | Some(built_in) => Ok(Self::BuiltIn(built_in)),
      | None => match CustomHandlerType::parse(text) {
        | Ok(custom) => Ok(Self::Custom(custom)),
        | Err(ParseCustomHandlerTypeError::BuiltInName(built_in)) => Ok(Self::BuiltIn(built_in)),
        | Err(ParseCustomHandlerTypeError::Empty) => Err(ParseHandlerTypeError::Empty),
      },
    }
  }

  /// Resolves a node's handler from raw `type` attribute bytes and its [`Shape`].
  ///
  /// When `type_bytes` is non-empty, it takes precedence over `shape`: a built-in name returns `Some(built_in)` and any
  /// other non-empty slice returns `None` (a custom handler). When `type_bytes` is empty, this falls back to
  /// `Some(shape.handler_type())`.
  #[must_use]
  pub const fn resolve_bytes(type_bytes: &[u8], shape: Shape) -> Option<BuiltInHandlerType> {
    match Self::classify_bytes(type_bytes) {
      | Ok(built_in) => built_in,
      | Err(ParseHandlerTypeError::Empty) => Some(shape.handler_type()),
    }
  }

  /// Resolves a node's handler from an optional explicit `type` attribute and its [`Shape`].
  ///
  /// When `node_type` is `Some`, it overrides the built-in handler derived from `shape`.
  #[must_use]
  pub fn resolve(node_type: Option<Self>, shape: Shape) -> Self {
    match node_type {
      | Some(handler) => handler,
      | None => Self::BuiltIn(shape.handler_type()),
    }
  }

  /// Resolves a node's handler from a raw `type` attribute string and its [`Shape`].
  ///
  /// A non-empty `type_attr` overrides `shape`; an empty `type_attr` falls back to `shape.handler_type()`.
  #[must_use]
  pub fn resolve_str(type_attr: &str, shape: Shape) -> Self {
    match Self::resolve_bytes(type_attr.as_bytes(), shape) {
      | Some(built_in) => Self::BuiltIn(built_in),
      | None => match CustomHandlerType::parse(type_attr) {
        | Ok(custom) => Self::Custom(custom),
        | Err(ParseCustomHandlerTypeError::BuiltInName(built_in)) => Self::BuiltIn(built_in),
        | Err(ParseCustomHandlerTypeError::Empty) => Self::BuiltIn(shape.handler_type()),
      },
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
// [impl->req~attractor-handler-type-classification~2]
// [impl->req~attractor-dot-type-overrides-shape~1]
