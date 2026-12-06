/// Why `NodeId::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseNodeIdError {
  /// The input was empty. An unset value is `Option<NodeId>`; turning an empty string into `None` is the job of an outer
  /// layer.
  Empty,
  /// The first character is not an ASCII letter or `_` (a digit, a symbol, a space, or a non-ASCII character).
  InvalidStart,
  /// A character after the first one is not an ASCII letter, an ASCII digit, or `_`.
  InvalidCharacter {
    /// The zero-based position of the first character that breaks the rule (1 or greater).
    index: usize,
  },
}
