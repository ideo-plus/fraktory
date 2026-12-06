/// Why `HandlerType::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseHandlerTypeError {
  /// The input was empty.
  Empty,
}
