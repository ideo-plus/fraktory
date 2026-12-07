//! A range of bytes of the log.

use core::ops::Range;

/// The bytes of one line of the log that the gate writes to standard error.
///
/// Only [`super::StderrPlan::new`] makes spans, so a span always lies inside the log it was planned for and shows at
/// most [`super::LINE_BYTES`] bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineSpan {
  pub(crate) start: usize,
  pub(crate) len: usize,
}

impl LineSpan {
  /// No bytes.
  pub(crate) const EMPTY: Self = Self { start: 0, len: 0 };

  /// The shown bytes, as a range of the log.
  #[must_use]
  pub const fn range(self) -> Range<usize> {
    self.start..self.start + self.len
  }
}
