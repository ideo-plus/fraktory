//! The pull request of a merge group.

const PREFIX: &[u8] = b"refs/heads/gh-readonly-queue/main/pr-";

/// The range of the pull request number in the head ref of a merge group, when the ref has the form
/// `refs/heads/gh-readonly-queue/main/pr-<digits>-<lowercase hex digits>` (the bash pattern
/// `^refs/heads/gh-readonly-queue/main/pr-([0-9]+)-[0-9a-f]+$` before #83). `None` for any other ref.
#[must_use]
pub const fn queue_pr_number(head_ref: &[u8]) -> Option<(usize, usize)> {
  if !has_prefix(head_ref) {
    return None;
  }
  let start = PREFIX.len();
  let end = digits_end(head_ref, start);
  if end == start || end >= head_ref.len() || head_ref[end] != b'-' || end + 1 >= head_ref.len() {
    return None;
  }
  if lower_hex_from(head_ref, end + 1) {
    Some((start, end))
  } else {
    None
  }
}

const fn has_prefix(head_ref: &[u8]) -> bool {
  if head_ref.len() < PREFIX.len() {
    return false;
  }
  let mut index = 0;
  while index < PREFIX.len() {
    if head_ref[index] != PREFIX[index] {
      return false;
    }
    index += 1;
  }
  true
}

/// The end of the run of ASCII digits that starts at `start`.
const fn digits_end(head_ref: &[u8], start: usize) -> usize {
  let mut end = start;
  while end < head_ref.len() && digit(head_ref[end]) {
    end += 1;
  }
  end
}

/// Whether every byte from `start` to the end is a digit or a lowercase letter from `a` to `f`.
const fn lower_hex_from(head_ref: &[u8], start: usize) -> bool {
  let mut index = start;
  while index < head_ref.len() {
    let byte = head_ref[index];
    if !digit(byte) && !(byte >= b'a' && byte <= b'f') {
      return false;
    }
    index += 1;
  }
  true
}

const fn digit(byte: u8) -> bool {
  byte >= b'0' && byte <= b'9'
}
