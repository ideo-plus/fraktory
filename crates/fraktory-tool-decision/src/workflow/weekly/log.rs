//! What the summary of the Veil check reads from its log.
//!
//! Each number is the last match in the log, as `grep -oE '<pattern>' | grep -oE '[0-9]+' | tail -n 1` read it in the
//! former step. A match never overlaps another. The first byte of a pattern recurs inside a match only as the second
//! `"` of `"elapsedMs":`, and the byte after it is `:`, not `e`, so no match starts there. The last match of a scan from
//! every position is therefore the last match of `grep -o`.

use crate::{gate::holds_at, workflow::queue_ref::digits_end};

/// The range of the digits of the last `<prefix><digits><suffix>` in `log`, where `<digits>` is the longest run of
/// ASCII digits after `prefix`. `None` when there is none.
#[must_use]
pub const fn last_number(log: &[u8], prefix: &[u8], suffix: &[u8]) -> Option<(usize, usize)> {
  let mut found = None;
  let mut at = 0;
  while at < log.len() {
    if let Some(range) = number_at(log, at, prefix, suffix) {
      found = Some(range);
    }
    at += 1;
  }
  found
}

/// The range of the digits of `<prefix><digits><suffix>` at `at`, if it is there.
const fn number_at(log: &[u8], at: usize, prefix: &[u8], suffix: &[u8]) -> Option<(usize, usize)> {
  if !holds_at(log, at, prefix) {
    return None;
  }
  let start = at + prefix.len();
  let end = digits_end(log, start);
  if end == start || !holds_at(log, end, suffix) {
    return None;
  }
  Some((start, end))
}

/// The milliseconds that Veil reported for the whole check: `[ok] No violation found (<n>ms)`.
#[must_use]
pub const fn checker_ms(log: &[u8]) -> Option<(usize, usize)> {
  last_number(log, b"[ok] No violation found (", b"ms)")
}

/// The number of states that Veil reached: `[Veil] Explored <n> states.`.
#[must_use]
pub const fn explored_states(log: &[u8]) -> Option<(usize, usize)> {
  last_number(log, b"[Veil] Explored ", b" states.")
}

/// The milliseconds of the exploration itself: `"elapsedMs":<n>`.
#[must_use]
pub const fn explore_ms(log: &[u8]) -> Option<(usize, usize)> {
  last_number(log, b"\"elapsedMs\":", b"")
}

/// Whether a line of the log says that the model checker started (`[Veil] Running Veil's model checker`).
#[must_use]
pub const fn starts_checker(line: &[u8]) -> bool {
  let mut at = 0;
  while at < line.len() {
    if holds_at(line, at, b"[Veil] Running Veil's model checker") {
      return true;
    }
    at += 1;
  }
  false
}
