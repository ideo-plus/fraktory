//! Byte comparisons on lines of a buffer.
//!
//! Every function reads by index in a `while` loop, because the standard equality of slices and the iterator chains
//! become bodiless declarations (axioms) in Aeneas. A line of a buffer is the range from a start up to the next `\n`
//! or the end of the buffer.

/// The end of the line that starts at `start`: the index of the next `\n`, or the length of `text`.
pub(crate) const fn line_end(text: &[u8], start: usize) -> usize {
  let mut index = start;
  while index < text.len() {
    if text[index] == b'\n' {
      return index;
    }
    index += 1;
  }
  text.len()
}

/// Whether `text` holds `pattern[pattern_start..pattern_end]` at `at`. A range that does not fit is `false`.
pub(crate) const fn holds_range_at(
  text: &[u8],
  at: usize,
  pattern: &[u8],
  pattern_start: usize,
  pattern_end: usize,
) -> bool {
  if pattern_end > pattern.len() || pattern_start > pattern_end || at > text.len() {
    return false;
  }
  if text.len() - at < pattern_end - pattern_start {
    return false;
  }
  let mut index = 0;
  while index < pattern_end - pattern_start {
    if text[at + index] != pattern[pattern_start + index] {
      return false;
    }
    index += 1;
  }
  true
}

/// Whether `text` holds all of `pattern` at `at`. A pattern that does not fit is `false`.
pub(crate) const fn holds_at(text: &[u8], at: usize, pattern: &[u8]) -> bool {
  holds_range_at(text, at, pattern, 0, pattern.len())
}

/// Whether the line `text[start..end]` ends with `suffix`.
pub(crate) const fn line_ends_with(text: &[u8], start: usize, end: usize, suffix: &[u8]) -> bool {
  if start > end || end - start < suffix.len() {
    return false;
  }
  holds_at(text, end - suffix.len(), suffix)
}

/// The index of the first `byte` in `text[start..end]`, or `end` when there is none.
pub(crate) const fn find_byte(text: &[u8], start: usize, end: usize, byte: u8) -> usize {
  let mut index = start;
  while index < end && index < text.len() {
    if text[index] == byte {
      return index;
    }
    index += 1;
  }
  end
}
