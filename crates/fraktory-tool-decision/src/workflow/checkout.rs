//! Whether the checkout of CI is the commit that the event names.

use super::equal;
use crate::gate::{holds_at, line_end};

const PARENT: &[u8] = b"parent ";
/// The length of [`PARENT`]. The loop reads this number instead of the constant slice, which Aeneas cannot borrow in
/// a loop.
const PARENT_LEN: usize = 7;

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
  parent_count(header, base, head) == 2
}

/// How many parents the header names, as long as the first is `base` and the second is `head`; 3 once a parent does
/// not match or there are more than two.
const fn parent_count(header: &[u8], base: &[u8], head: &[u8]) -> usize {
  let mut parents = 0;
  let mut start = 0;
  while start < header.len() && parents < 3 {
    let end = line_end(header, start);
    if end == start {
      return parents;
    }
    if starts_with_parent(header, start, end) {
      parents = next_count(header, start + PARENT_LEN, end, parents, base, head);
    }
    if end >= header.len() {
      return parents;
    }
    start = end + 1;
  }
  parents
}

/// The count after the parent line whose fields start at `start`: one more when the parent is the expected one, 3
/// when it is not or when two parents were already counted.
const fn next_count(header: &[u8], start: usize, end: usize, parents: usize, base: &[u8], head: &[u8]) -> usize {
  let field_start = skip_blanks(header, start, end);
  let field_end = field_end(header, field_start, end);
  let matches = if parents == 0 {
    equal_range(header, field_start, field_end, base)
  } else if parents == 1 {
    equal_range(header, field_start, field_end, head)
  } else {
    false
  };
  if matches {
    parents + 1
  } else {
    3
  }
}

/// Whether the checkout is the head of the merge group: `head` is not empty and equals `checkout` (`git rev-parse
/// --verify HEAD`).
#[must_use]
pub const fn merge_group_head(checkout: &[u8], head: &[u8]) -> bool {
  !head.is_empty() && equal(checkout, head)
}

/// Whether the checkout is the head of the merge group and `base` appears on the first-parent chain of `HEAD`
/// (`git rev-list --first-parent --skip=1 HEAD`).
///
/// Both `base` and `head` must be non-empty, `checkout` must equal `head`, and `first_parents` must contain a line
/// equal to `base`.
#[must_use]
pub const fn merge_group_first_parent(checkout: &[u8], base: &[u8], head: &[u8], first_parents: &[u8]) -> bool {
  if base.is_empty() || !merge_group_head(checkout, head) {
    return false;
  }
  contains_line(first_parents, base)
}

/// Whether `lines` (newline-separated) contains an exact line equal to `target`.
const fn contains_line(lines: &[u8], target: &[u8]) -> bool {
  let mut start = 0;
  while start < lines.len() {
    let end = line_end(lines, start);
    if equal_range(lines, start, end, target) {
      return true;
    }
    if end >= lines.len() {
      return false;
    }
    start = end + 1;
  }
  false
}

const fn starts_with_parent(text: &[u8], start: usize, end: usize) -> bool {
  start <= end && end - start >= PARENT_LEN && holds_at(text, start, PARENT)
}

const fn blank(byte: u8) -> bool {
  byte == b' ' || byte == b'\t'
}

/// The first index from `start` that is not a blank, at most `end`.
const fn skip_blanks(text: &[u8], start: usize, end: usize) -> usize {
  let mut index = start;
  while index < end && index < text.len() && blank(text[index]) {
    index += 1;
  }
  index
}

/// The end of the field that starts at `start`: the first blank, at most `end`.
const fn field_end(text: &[u8], start: usize, end: usize) -> usize {
  let mut index = start;
  while index < end && index < text.len() && !blank(text[index]) {
    index += 1;
  }
  index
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

const _: () = assert!(PARENT_LEN == PARENT.len());
