//! Whether the failures of the red tests point at a changed file.

use super::bytes::{find_byte, holds_at, holds_range_at, line_end, line_ends_with};

const RS: &[u8] = b".rs";
const QNT: &[u8] = b".qnt";
const ERROR: &[u8] = b"error";
const WARNING: &[u8] = b"warning";
const ARROW: &[u8] = b"--> ";
const PANICKED_AT: &[u8] = b"panicked at ";

/// Whether the failures in `log` (the output of the red tests) point at a line of `changed`.
///
/// A changed `.rs` file counts when it is the file of a failure location: the location after `-->` in a compile
/// error (not in a warning), or after `panicked at `, up to the first `:`. A changed `.qnt` file counts when its file
/// name appears anywhere in the log. This is what `gate.sh` did with `awk`, `grep -o`, and `grep -F`.
#[must_use]
pub const fn failure_points_at_change(log: &[u8], changed: &[u8]) -> bool {
  let mut start = 0;
  while start < changed.len() {
    let end = line_end(changed, start);
    if ends_with_rs(changed, start, end) {
      if log_names_file(log, changed, start, end) {
        return true;
      }
    } else if ends_with_qnt(changed, start, end)
      && log_contains(log, changed, base_name_start(changed, start, end), end)
    {
      return true;
    }
    if end >= changed.len() {
      return false;
    }
    start = end + 1;
  }
  false
}

/// Where the file name of the path `text[start..end]` starts: after its last `/`.
const fn base_name_start(text: &[u8], start: usize, end: usize) -> usize {
  let mut index = end;
  while index > start {
    if text[index - 1] == b'/' {
      return index;
    }
    index -= 1;
  }
  start
}

/// Whether `log` holds `text[start..end]` anywhere.
const fn log_contains(log: &[u8], text: &[u8], start: usize, end: usize) -> bool {
  let mut at = 0;
  while at < log.len() {
    if holds_range_at(log, at, text, start, end) {
      return true;
    }
    at += 1;
  }
  false
}

/// Whether a failure location in `log` names the file `path[start..end]`.
const fn log_names_file(log: &[u8], path: &[u8], start: usize, end: usize) -> bool {
  let mut in_error = false;
  let mut line = 0;
  while line < log.len() {
    let line_stop = line_end(log, line);
    if error_heading(log, line, line_stop) {
      in_error = true;
    } else if starts_with_warning(log, line) {
      in_error = false;
    } else if in_error {
      if let Some(location) = arrow_location(log, skip_spaces(log, line, line_stop), line_stop) {
        if location_names(log, location, line_stop, path, start, end) {
          return true;
        }
      }
    }
    if panic_names(log, line, line_stop, path, start, end) {
      return true;
    }
    if line_stop >= log.len() {
      return false;
    }
    line = line_stop + 1;
  }
  false
}

/// `^error(\[[A-Z0-9]+\])?:` on the line `log[line..line_stop]`.
const fn error_heading(log: &[u8], line: usize, line_stop: usize) -> bool {
  if !holds_at(log, line, ERROR) || line + ERROR.len() >= line_stop {
    return false;
  }
  let after = line + ERROR.len();
  if log[after] == b':' {
    return true;
  }
  if log[after] != b'[' {
    return false;
  }
  let index = code_end(log, after + 1, line_stop);
  // `index + 1 < line_stop` と書くと、長さが usize::MAX のスライスで index + 1 があふれうる。
  index > after + 1 && index < line_stop && line_stop - index > 1 && log[index] == b']' && log[index + 1] == b':'
}

/// The end of the run of `[A-Z0-9]` in `log[from..stop]` that starts at `from`.
const fn code_end(log: &[u8], from: usize, stop: usize) -> usize {
  let mut index = from;
  while index < stop && index < log.len() {
    if !upper_or_digit(log[index]) {
      return index;
    }
    index += 1;
  }
  index
}

/// `[A-Z0-9]`. Written out, because `is_ascii_uppercase` and `is_ascii_digit` become axioms in Aeneas.
const fn upper_or_digit(byte: u8) -> bool {
  (byte >= b'A' && byte <= b'Z') || (byte >= b'0' && byte <= b'9')
}

/// The index of the first byte after the spaces that start `log[line..line_stop]`.
const fn skip_spaces(log: &[u8], line: usize, line_stop: usize) -> usize {
  let mut index = line;
  while index < line_stop && log[index] == b' ' {
    index += 1;
  }
  index
}

/// Whether a `panicked at <location>` on the line `log[line..line_stop]` names the file.
const fn panic_names(log: &[u8], line: usize, line_stop: usize, path: &[u8], start: usize, end: usize) -> bool {
  let mut at = line;
  while at < line_stop {
    if let Some(location) = panic_location(log, at, line_stop) {
      let location_end = find_byte(log, location, line_stop, b' ');
      if location_names(log, location, location_end, path, start, end) {
        return true;
      }
      at = location_end;
    } else {
      at += 1;
    }
  }
  false
}

/// Whether the location `log[location..location_end]`, up to its first `:`, is the file `path[start..end]`.
const fn location_names(
  log: &[u8],
  location: usize,
  location_end: usize,
  path: &[u8],
  start: usize,
  end: usize,
) -> bool {
  let file_end = find_byte(log, location, location_end, b':');
  start <= end
    && file_end >= location
    && file_end - location == end - start
    && holds_range_at(log, location, path, start, end)
}

// The constants are read only in the functions below, outside any loop: Aeneas cannot join loop states that borrow a
// global.

/// Whether the line `text[start..end]` ends with `.rs`.
const fn ends_with_rs(text: &[u8], start: usize, end: usize) -> bool {
  line_ends_with(text, start, end, RS)
}

/// Whether the line `text[start..end]` ends with `.qnt`.
const fn ends_with_qnt(text: &[u8], start: usize, end: usize) -> bool {
  line_ends_with(text, start, end, QNT)
}

/// Whether the line of `log` that starts at `line` starts with `warning`.
const fn starts_with_warning(log: &[u8], line: usize) -> bool {
  holds_at(log, line, WARNING)
}

/// Where the location starts when `log` holds `--> ` at `at`, within the line that ends at `line_stop`.
const fn arrow_location(log: &[u8], at: usize, line_stop: usize) -> Option<usize> {
  if holds_at(log, at, ARROW) && at + ARROW.len() <= line_stop {
    Some(at + ARROW.len())
  } else {
    None
  }
}

/// Where the location starts when `log` holds `panicked at ` at `at`, within the line that ends at `line_stop`.
const fn panic_location(log: &[u8], at: usize, line_stop: usize) -> Option<usize> {
  if holds_at(log, at, PANICKED_AT) && at + PANICKED_AT.len() <= line_stop {
    Some(at + PANICKED_AT.len())
  } else {
    None
  }
}
