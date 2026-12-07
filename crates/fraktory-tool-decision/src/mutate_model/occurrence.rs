//! Where a replacement hits its source.

use crate::gate::holds_at;

/// How many times the text to replace occurs in the source, without overlaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occurrence {
  /// The text to replace is empty.
  EmptyNeedle,
  /// The text occurs exactly once, at the byte offset.
  Once(usize),
  /// The text occurs this many times (0, or 2 and more).
  Times(usize),
}

impl Occurrence {
  /// Counts the occurrences of `needle` in `text`. After each occurrence the search goes on after its end, as
  /// `String.prototype.indexOf` from the end of the last match does.
  #[must_use]
  pub const fn of(text: &[u8], needle: &[u8]) -> Self {
    if needle.is_empty() {
      return Self::EmptyNeedle;
    }
    let mut count = 0;
    let mut first = text.len();
    let mut at = 0;
    while at < text.len() && text.len() - at >= needle.len() {
      if holds_at(text, at, needle) {
        if count == 0 {
          first = at;
        }
        count += 1;
        at += needle.len();
      } else {
        at += 1;
      }
    }
    if count == 1 {
      Self::Once(first)
    } else {
      Self::Times(count)
    }
  }
}
