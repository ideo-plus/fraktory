//! A range of bytes of the output of a test.

use core::ops::Range;

/// A name in the output of the model-based test, as a range of its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
  pub(crate) start: usize,
  pub(crate) end: usize,
}

impl Span {
  /// The bytes of the name, as a range of the output.
  #[must_use]
  pub const fn range(self) -> Range<usize> {
    self.start..self.end
  }
}
