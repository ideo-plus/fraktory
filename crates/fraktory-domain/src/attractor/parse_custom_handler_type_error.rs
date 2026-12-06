use super::BuiltInHandlerType;

/// Why `CustomHandlerType::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseCustomHandlerTypeError {
  /// The input was empty.
  Empty,
  /// The input equals a built-in handler name. Holds the built-in handler it matched.
  BuiltInName(BuiltInHandlerType),
}
