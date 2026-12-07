//! Whether the checkout of CI is the commit that the event names.

use super::equal;

const PARENT: &[u8] = b"parent ";

/// Whether the commit is the test merge of a pull request: `base` and `head` are not empty, and the parents in the
/// header of the commit (`git cat-file commit`) are exactly `base` and then `head`.
///
/// A parent is the second field of a header line that starts with `parent `, before the first empty line, as
/// `awk '/^$/ { body = 1 } !body && /^parent / { print $2 }'` printed it in `.github/workflows/ci.yml` before #83.
#[must_use]
pub const fn test_merge(header: &[u8], base: &[u8], head: &[u8]) -> bool {
  if base.is_empty() || head.is_empty() {
    return false;
  }
  let mut parents = 0;
  let mut start = 0;
  while start < header.len() {
    let end = line_end(header, start);
    if end == start {
      return parents == 2;
    }
    if starts_with_parent(header, start, end) {
      let (field_start, field_end) = second_field(header, start + PARENT.len(), end);
      let expected = if parents == 0 { base } else { head };
      if parents >= 2 || !equal_range(header, field_start, field_end, expected) {
        return false;
      }
      parents += 1;
    }
    start = end + 1;
  }
  parents == 2
}

/// Whether the checkout is the head of the merge group: `head` is not empty and equals `checkout` (`git rev-parse
/// --verify HEAD`).
#[must_use]
pub const fn merge_group_head(checkout: &[u8], head: &[u8]) -> bool {
  !head.is_empty() && equal(checkout, head)
}

/// The end of the line that starts at `start`: the index of the next `\n`, or the length of `text`.
const fn line_end(text: &[u8], start: usize) -> usize {
  let mut index = start;
  while index < text.len() {
    if text[index] == b'\n' {
      return index;
    }
    index += 1;
  }
  text.len()
}

const fn starts_with_parent(text: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > text.len() || end - start < PARENT.len() {
    return false;
  }
  let mut index = 0;
  while index < PARENT.len() {
    if text[start + index] != PARENT[index] {
      return false;
    }
    index += 1;
  }
  true
}

const fn blank(byte: u8) -> bool {
  byte == b' ' || byte == b'\t'
}

/// The range of the first field of `text[start..end]` after the blanks (the field after `parent `).
const fn second_field(text: &[u8], start: usize, end: usize) -> (usize, usize) {
  let mut field_start = start;
  while field_start < end && field_start < text.len() && blank(text[field_start]) {
    field_start += 1;
  }
  let mut field_end = field_start;
  while field_end < end && field_end < text.len() && !blank(text[field_end]) {
    field_end += 1;
  }
  (field_start, field_end)
}

/// Whether `text[start..end]` holds the bytes of `expected`.
const fn equal_range(text: &[u8], start: usize, end: usize, expected: &[u8]) -> bool {
  if start > end || end > text.len() || end - start != expected.len() {
    return false;
  }
  let mut index = 0;
  while index < expected.len() {
    if text[start + index] != expected[index] {
      return false;
    }
    index += 1;
  }
  true
}
