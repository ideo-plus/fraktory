//! A range of bytes of the log.

/// The bytes `log[start..start + len]` of one line of the log that the gate writes to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineSpan {
  /// Where the shown part of the line starts.
  pub start: usize,
  /// How many bytes of the line are shown.
  pub len: usize,
}

impl LineSpan {
  /// No bytes.
  pub const EMPTY: Self = Self { start: 0, len: 0 };
}
