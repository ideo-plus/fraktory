//! The first divergence in the output of the model-based test.

use super::{ItemAt, Span};
use crate::gate::holds_at;

/// The heading with which quint-connect 0.1.2 reports that the states diverge.
const HEADING: &[u8] = b"Specification and implementation states diverge";
/// The mark that a driver writes when it fails to convert a value of the model, followed by the action and a space.
const PARSE_MARKER: &[u8] = b"driver parse failed: action=";
/// What quint-connect writes before the name of each action it replays (with `QUINT_VERBOSE`).
const ACTION_TAKEN: &[u8] = b"Action taken: ";
const NO_BREAK_SPACE: &[u8] = &[0xc2, 0xa0];
const OGHAM_SPACE_MARK: &[u8] = &[0xe1, 0x9a, 0x80];
const GENERAL_PUNCTUATION: &[u8] = &[0xe2, 0x80];
const MEDIUM_MATHEMATICAL_SPACE: &[u8] = &[0xe2, 0x81, 0x9f];
const IDEOGRAPHIC_SPACE: &[u8] = &[0xe3, 0x80, 0x80];
const BYTE_ORDER_MARK: &[u8] = &[0xef, 0xbb, 0xbf];

/// Where the output of the model-based test names its first divergence: the action and the item.
///
/// The output is the standard output of `cargo test` followed by its standard error. [`MismatchAt::read`] follows the
/// three regular expressions of `scripts/mutate-model.mjs` byte for byte, including the whitespace of `\s` and the
/// line terminators of `^` in JavaScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MismatchAt {
  /// The name of the action.
  pub action: Span,
  /// The item.
  pub item: ItemAt,
}

impl MismatchAt {
  /// Reads the first divergence from the output, or `None` when the output names none.
  ///
  /// A parse failure (`driver parse failed: action=<action> `) that comes before the heading of a divergence wins, with
  /// the item `parse`. Otherwise the action is the last `Action taken: <action>` before the heading, and the item is
  /// the first field on a removed line (`-    <field>:`) after it.
  #[must_use]
  pub const fn read(output: &[u8]) -> Option<Self> {
    let heading = find(output, 0, output.len(), HEADING);
    if let Some(at) = marker_at(output) {
      let before_heading = match heading {
        | Some(heading_at) => at < heading_at,
        | None => true,
      };
      if before_heading {
        let start = at + PARSE_MARKER.len();
        let action = Span { start, end: identifier_end(output, start, output.len()) };
        return Some(Self { action, item: ItemAt::Parse });
      }
    }
    let Some(heading_at) = heading else {
      return None;
    };
    let Some(action) = last_action(output, heading_at) else {
      return None;
    };
    match first_field(output, heading_at) {
      | Some(field) => Some(Self { action, item: ItemAt::Field(field) }),
      | None => None,
    }
  }
}

/// The first offset at or after `from` where all of `pattern` lies within `text[..end]`.
const fn find(text: &[u8], from: usize, end: usize, pattern: &[u8]) -> Option<usize> {
  let end = if end > text.len() { text.len() } else { end };
  let mut at = from;
  while at < end && end - at >= pattern.len() {
    if holds_at(text, at, pattern) {
      return Some(at);
    }
    at += 1;
  }
  None
}

// is_ascii_alphabetic などは Aeneas で中身のない宣言になるので、範囲で比べる。
const fn identifier_start(byte: u8) -> bool {
  (byte >= b'A' && byte <= b'Z') || (byte >= b'a' && byte <= b'z') || byte == b'_'
}

const fn identifier_byte(byte: u8) -> bool {
  identifier_start(byte) || (byte >= b'0' && byte <= b'9')
}

/// The end of `[A-Za-z_][A-Za-z0-9_]*` at `start` within `text[..end]`, or `start` when no identifier starts there.
const fn identifier_end(text: &[u8], start: usize, end: usize) -> usize {
  let end = if end > text.len() { text.len() } else { end };
  if start >= end || !identifier_start(text[start]) {
    return start;
  }
  let mut at = start + 1;
  while at < end && identifier_byte(text[at]) {
    at += 1;
  }
  at
}

/// Where the first parse failure starts: `driver parse failed: action=` followed by an identifier and a space.
const fn marker_at(output: &[u8]) -> Option<usize> {
  let mut from = 0;
  while from < output.len() {
    let Some((at, start)) = find_marker(output, from) else {
      return None;
    };
    let end = identifier_end(output, start, output.len());
    if end > start && end < output.len() && output[end] == b' ' {
      return Some(at);
    }
    from = at + 1;
  }
  None
}

// 定数のスライスをループのある関数の中で読むと Aeneas が止まるので、定数はループの無い関数で読む
// （docs/lean-verification.md の「適用範囲の制約」）。

/// The first parse marker at or after `from`, and where the action after it starts.
const fn find_marker(output: &[u8], from: usize) -> Option<(usize, usize)> {
  match find(output, from, output.len(), PARSE_MARKER) {
    | Some(at) => Some((at, at + PARSE_MARKER.len())),
    | None => None,
  }
}

/// The first `Action taken: ` within `output[from..end]`, and where the action after it starts.
const fn find_action_taken(output: &[u8], from: usize, end: usize) -> Option<(usize, usize)> {
  match find(output, from, end, ACTION_TAKEN) {
    | Some(at) => Some((at, at + ACTION_TAKEN.len())),
    | None => None,
  }
}

/// The name of the last action in `output[..end]`, matching `Action taken: <action>` from the start without overlaps.
const fn last_action(output: &[u8], end: usize) -> Option<Span> {
  let mut found = false;
  let mut last_start = 0;
  let mut last_end = 0;
  let mut from = 0;
  while from < end {
    let Some((at, start)) = find_action_taken(output, from, end) else {
      break;
    };
    let name_end = identifier_end(output, start, end);
    if name_end > start {
      found = true;
      last_start = start;
      last_end = name_end;
      from = name_end;
    } else {
      from = at + 1;
    }
  }
  if found {
    Some(Span { start: last_start, end: last_end })
  } else {
    None
  }
}

/// The first field of `^\s*-\s+([A-Za-z_][A-Za-z0-9_]*):` in `output[from..]`, where `^` is `from` or just after a line
/// terminator.
const fn first_field(output: &[u8], from: usize) -> Option<Span> {
  let mut line = from;
  while line <= output.len() {
    if let Some(field) = field_at(output, line) {
      return Some(field);
    }
    line = match next_line(output, line) {
      | Some(next) => next,
      | None => return None,
    };
  }
  None
}

/// `\s*-\s+([A-Za-z_][A-Za-z0-9_]*):` at `line`. Each part matches greedily and no shorter match can succeed, so one
/// pass decides it.
const fn field_at(output: &[u8], line: usize) -> Option<Span> {
  let dash = skip_spaces(output, line);
  if dash >= output.len() || output[dash] != b'-' {
    return None;
  }
  let start = skip_spaces(output, dash + 1);
  if start == dash + 1 {
    return None;
  }
  let end = identifier_end(output, start, output.len());
  if end == start || end >= output.len() || output[end] != b':' {
    return None;
  }
  Some(Span { start, end })
}

/// The offset just after the first line terminator (`\n`, `\r`, U+2028, U+2029) at or after `from`.
const fn next_line(output: &[u8], from: usize) -> Option<usize> {
  let mut at = from;
  while at < output.len() {
    let len = terminator_len(output, at);
    if len > 0 {
      return Some(at + len);
    }
    at += 1;
  }
  None
}

/// How many bytes the line terminator at `at` takes, or 0 when none starts there.
const fn terminator_len(output: &[u8], at: usize) -> usize {
  if at >= output.len() {
    return 0;
  }
  if output[at] == b'\n' || output[at] == b'\r' {
    return 1;
  }
  if holds_at(output, at, GENERAL_PUNCTUATION)
    && at + 2 < output.len()
    && (output[at + 2] == 0xa8 || output[at + 2] == 0xa9)
  {
    return 3;
  }
  0
}

/// The offset of the first byte at or after `at` that does not start a whitespace character of `\s`.
const fn skip_spaces(output: &[u8], at: usize) -> usize {
  let mut at = at;
  while at < output.len() {
    let len = space_len(output, at);
    if len == 0 {
      return at;
    }
    at += len;
  }
  at
}

/// How many bytes the whitespace character of `\s` at `at` takes, or 0 when none starts there. `\s` in JavaScript is
/// `[\t\n\v\f\r ]` plus U+00A0, U+1680, U+2000..=U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, and U+FEFF.
const fn space_len(output: &[u8], at: usize) -> usize {
  if at >= output.len() {
    return 0;
  }
  let byte = output[at];
  if byte == b' ' || (byte >= 0x09 && byte <= 0x0d) {
    return 1;
  }
  if holds_at(output, at, NO_BREAK_SPACE) {
    return 2;
  }
  if holds_at(output, at, OGHAM_SPACE_MARK)
    || holds_at(output, at, MEDIUM_MATHEMATICAL_SPACE)
    || holds_at(output, at, IDEOGRAPHIC_SPACE)
    || holds_at(output, at, BYTE_ORDER_MARK)
  {
    return 3;
  }
  if holds_at(output, at, GENERAL_PUNCTUATION) && at + 2 < output.len() {
    let last = output[at + 2];
    if (last >= 0x80 && last <= 0x8a) || last == 0xa8 || last == 0xa9 || last == 0xaf {
      return 3;
    }
  }
  0
}
