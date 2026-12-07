//! The crate directories that `scripts/verify-lean.sh` translates to Lean.

use super::bytes::{find_byte, holds_at, line_end};

const TRANSLATE: &[u8] = b"  translate ";

/// One line `  translate <dir> ...` of `scripts/verify-lean.sh`: the range of `<dir>` in the script and where the next
/// line starts. `gate.sh` read these lines with `sed -n 's|^  translate \([^ ]*\) .*|\1|p'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslateDir {
  /// Where `<dir>` starts.
  pub start: usize,
  /// Where `<dir>` ends (the space after it).
  pub end: usize,
  /// Where the line after this one starts, or the length of the script.
  pub next: usize,
}

impl TranslateDir {
  /// The first `translate` line at or after the line that starts at `from`, or `None` when there is none.
  ///
  /// `<dir>` is every byte up to the first space after `  translate `, and a space must follow it, as in the
  /// expression of `sed`. `<dir>` may be empty.
  #[must_use]
  pub const fn find(script: &[u8], from: usize) -> Option<Self> {
    let mut start = from;
    while start < script.len() {
      let end = line_end(script, start);
      let next = if end < script.len() { end + 1 } else { end };
      if let Some(dir_start) = dir_start(script, start, end) {
        let dir_end = find_byte(script, dir_start, end, b' ');
        if dir_end < end {
          return Some(Self { start: dir_start, end: dir_end, next });
        }
      }
      start = next;
    }
    None
  }

  /// Whether `gate.sh` could read the crates: `sed` printed something other than one empty line. With no `translate`
  /// line, or with a single one whose `<dir>` is empty, `gate.sh` stopped with exit code 1.
  #[must_use]
  pub const fn readable(script: &[u8]) -> bool {
    match Self::find(script, 0) {
      | None => false,
      | Some(first) => first.end > first.start || Self::find(script, first.next).is_some(),
    }
  }
}

/// Where `<dir>` starts when the line `script[start..end]` starts with `  translate `.
///
/// The constant is read only here, outside any loop: Aeneas cannot join loop states that borrow a global.
const fn dir_start(script: &[u8], start: usize, end: usize) -> Option<usize> {
  if holds_at(script, start, TRANSLATE) && start + TRANSLATE.len() <= end {
    Some(start + TRANSLATE.len())
  } else {
    None
  }
}
