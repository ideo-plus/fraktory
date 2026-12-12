//! Whether the checkout of CI is the commit that the event names.

use super::equal;
use crate::gate::{holds_at, line_end};

const PARENT: &[u8] = b"parent ";
/// The length of [`PARENT`]. The loop reads this number instead of the constant slice, which Aeneas cannot borrow in
/// a loop.
const PARENT_LEN: usize = 7;

/// Whether the commit is the test merge of a pull request: `base` and `head` are not empty, the commit header
/// (`git cat-file commit`) has exactly two non-empty parents `[actual_base, actual_head]`, `actual_head` equals
/// `head`, and either `actual_base` equals `base` or `base_first_parents` (`git rev-list --first-parent
/// <actual_base>`) starts with `actual_base` and contains `base` as an exact line.
///
/// A parent is the second field of a header line that starts with `parent `, before the first empty line, as
/// `awk '/^$/ { body = 1 } !body && /^parent / { print $2 }'` printed it in `.github/workflows/ci.yml` before #83.
#[must_use]
pub const fn test_merge(header: &[u8], base: &[u8], head: &[u8], base_first_parents: &[u8]) -> bool {
  if base.is_empty() || head.is_empty() {
    return false;
  }
  parent_count(header, base, head, base_first_parents) == 2
}

/// How many parents the header names, as long as the first matches `base` (directly or via `base_first_parents`) and
/// the second is `head`; 3 once a parent does not match or there are more than two.
const fn parent_count(header: &[u8], base: &[u8], head: &[u8], base_first_parents: &[u8]) -> usize {
  let mut parents = 0;
  let mut start = 0;
  while start < header.len() && parents < 3 {
    let end = line_end(header, start);
    if end == start {
      return parents;
    }
    if starts_with_parent(header, start, end) {
      parents = next_count(header, start + PARENT_LEN, end, parents, base, head, base_first_parents);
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
const fn next_count(
  header: &[u8],
  start: usize,
  end: usize,
  parents: usize,
  base: &[u8],
  head: &[u8],
  base_first_parents: &[u8],
) -> usize {
  let field_start = skip_blanks(header, start, end);
  let field_end = field_end(header, field_start, end);
  let matches = if parents == 0 {
    base_matches(header, field_start, field_end, base, base_first_parents)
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

/// Whether `header[field_start..field_end]` (the first parent of a pull request test merge) is non-empty and either
/// equals `base` or is the first line of `base_first_parents` with `base` appearing on that first-parent chain.
const fn base_matches(
  header: &[u8],
  field_start: usize,
  field_end: usize,
  base: &[u8],
  base_first_parents: &[u8],
) -> bool {
  if field_start >= field_end {
    return false;
  }
  if equal_range(header, field_start, field_end, base) {
    return true;
  }
  if base_first_parents.is_empty() {
    return false;
  }
  let first_end = line_end(base_first_parents, 0);
  equal_ranges(header, field_start, field_end, base_first_parents, 0, first_end)
    && contains_line(base_first_parents, base)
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

/// Whether `left[left_start..left_end]` and `right[right_start..right_end]` hold the same bytes.
const fn equal_ranges(
  left: &[u8],
  left_start: usize,
  left_end: usize,
  right: &[u8],
  right_start: usize,
  right_end: usize,
) -> bool {
  if left_start > left_end || left_end > left.len() || right_start > right_end || right_end > right.len() {
    return false;
  }
  let len = left_end - left_start;
  if right_end - right_start != len {
    return false;
  }
  let mut index = 0;
  while index < len {
    if left[left_start + index] != right[right_start + index] {
      return false;
    }
    index += 1;
  }
  true
}

const _: () = assert!(PARENT_LEN == PARENT.len());
