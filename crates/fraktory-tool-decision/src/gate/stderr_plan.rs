//! What the gate writes to standard error.

use super::{bytes::line_end, LineSpan};

/// How many lines of the end of the log the gate shows (`tail -n 40`).
pub const TAIL_LINES: usize = 40;
/// How many bytes of each line the gate shows (`cut -c1-300` in the C locale that TAKT gives the gate).
pub const LINE_BYTES: usize = 300;
/// The most bytes the gate writes to standard error.
///
/// TAKT fails the step when standard output and standard error together exceed 65,536 bytes, counted after it decodes
/// them as UTF-8. The decoder turns an invalid byte into U+FFFD, which is 3 bytes, so a byte of the log may count as 3.
/// The longest result word on standard output (`PARTIAL_SUCCESS`) is 15 bytes. 3 × 21,840 + 15 = 65,535.
pub const STDERR_LIMIT: usize = 21_840;
/// The most bytes of the reason line (without its newline). The tail of the log takes at most
/// `TAIL_LINES × (LINE_BYTES + 1)` bytes, and the reason line takes the rest of [`STDERR_LIMIT`] with its newline.
pub const HEADER_LIMIT: usize = STDERR_LIMIT - 1 - TAIL_LINES * (LINE_BYTES + 1);

/// What the gate writes to standard error: the first `header_len` bytes of the reason line and a newline, then each
/// line span of the log followed by a newline.
///
/// `gate.sh` wrote the reason line and then `tail -n 40 <log> | cut -c1-300` when the log was not empty. A reason line
/// longer than [`HEADER_LIMIT`] is cut, so that the whole stays within [`STDERR_LIMIT`]. The reason lines of `gate.sh`
/// are far shorter: the longest holds a path of the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StderrPlan {
  // 値を作るのは new だけにする。フィールドを公開すると、header_len や len の大きな値で written があふれうる。
  header_len: usize,
  lines: [LineSpan; TAIL_LINES],
  count: usize,
}

impl StderrPlan {
  /// Plans what to write for a reason line of `header_len` bytes and the log `log`.
  #[must_use]
  pub const fn new(header_len: usize, log: &[u8]) -> Self {
    let header_len = if header_len > HEADER_LIMIT { HEADER_LIMIT } else { header_len };
    let mut plan = Self { header_len, lines: [LineSpan::EMPTY; TAIL_LINES], count: 0 };
    if log.is_empty() {
      return plan;
    }
    let content_end = if log[log.len() - 1] == b'\n' { log.len() - 1 } else { log.len() };
    let mut start = tail_start(log, content_end);
    while plan.count < TAIL_LINES {
      let end = line_end(log, start);
      let end = if end > content_end { content_end } else { end };
      let len = end - start;
      plan.lines[plan.count] = LineSpan { start, len: if len > LINE_BYTES { LINE_BYTES } else { len } };
      plan.count += 1;
      if end >= content_end {
        return plan;
      }
      start = end + 1;
    }
    plan
  }

  /// How many bytes of the reason line to write.
  #[must_use]
  pub const fn header_len(&self) -> usize {
    self.header_len
  }

  /// The lines of the log to write, in order.
  #[must_use]
  pub fn lines(&self) -> &[LineSpan] {
    &self.lines[..self.count]
  }

  /// How many bytes the plan writes: the reason line, the lines of the log, and a newline after each.
  #[must_use]
  pub const fn written(&self) -> usize {
    let mut total = self.header_len + 1;
    let mut index = 0;
    while index < self.count && index < TAIL_LINES {
      total += self.lines[index].len + 1;
      index += 1;
    }
    total
  }
}

/// Where the last [`TAIL_LINES`] lines of `log[..content_end]` start: just after the [`TAIL_LINES`]-th newline from
/// the end, or 0 when there are fewer lines.
const fn tail_start(log: &[u8], content_end: usize) -> usize {
  let mut newlines = 0;
  let mut index = if content_end > log.len() { log.len() } else { content_end };
  while index > 0 {
    if log[index - 1] == b'\n' {
      newlines += 1;
      if newlines == TAIL_LINES {
        return index;
      }
    }
    index -= 1;
  }
  0
}
