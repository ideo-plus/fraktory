/// Why `BuiltInHandlerType::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseBuiltInHandlerTypeError {
  /// The input was empty.
  Empty,
  /// The input is not in the table of built-in handler names.
  UnlistedName,
}
