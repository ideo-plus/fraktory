//! The pull request of a merge group.

const PREFIX: &[u8] = b"refs/heads/gh-readonly-queue/main/pr-";

/// The range of the pull request number in the head ref of a merge group, when the ref has the form
/// `refs/heads/gh-readonly-queue/main/pr-<digits>-<lowercase hex digits>` (the bash pattern
/// `^refs/heads/gh-readonly-queue/main/pr-([0-9]+)-[0-9a-f]+$` before #83). `None` for any other ref.
#[must_use]
pub const fn queue_pr_number(head_ref: &[u8]) -> Option<(usize, usize)> {
  if head_ref.len() < PREFIX.len() {
    return None;
  }
  let mut index = 0;
  while index < PREFIX.len() {
    if head_ref[index] != PREFIX[index] {
      return None;
    }
    index += 1;
  }
  let start = PREFIX.len();
  let mut end = start;
  while end < head_ref.len() && digit(head_ref[end]) {
    end += 1;
  }
  if end == start || end >= head_ref.len() || head_ref[end] != b'-' {
    return None;
  }
  let mut hex = end + 1;
  if hex >= head_ref.len() {
    return None;
  }
  while hex < head_ref.len() {
    let byte = head_ref[hex];
    if !digit(byte) && !(byte >= b'a' && byte <= b'f') {
      return None;
    }
    hex += 1;
  }
  Some((start, end))
}

const fn digit(byte: u8) -> bool {
  byte >= b'0' && byte <= b'9'
}
