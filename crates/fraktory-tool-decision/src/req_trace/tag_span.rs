//! Parsed spans of an OpenFastTrace coverage tag.

use super::{
  bytes::{is_ascii_digit, is_ascii_lowercase},
  RequirementIdSpan,
};

/// Validated byte spans and revision of a coverage tag within a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagSpan {
  /// Start byte offset of `<artifact>` within the line.
  pub artifact_start: usize,
  /// Exclusive end byte offset of `<artifact>` within the line.
  pub artifact_end: usize,
  /// Start byte offset of `<name>` within the line.
  pub name_start: usize,
  /// Exclusive end byte offset of `<name>` within the line.
  pub name_end: usize,
  /// Parsed requirement revision number.
  pub revision: u32,
}

const fn find_last_open_bracket(line: &[u8], limit: usize) -> Option<usize> {
  let mut i = limit;
  while i > 0 {
    i -= 1;
    if line[i] == b'[' {
      return Some(i);
    }
  }
  None
}

const fn find_close_bracket(line: &[u8], start: usize) -> Option<usize> {
  let mut i = start;
  while i < line.len() {
    if line[i] == b']' {
      return Some(i);
    }
    i += 1;
  }
  None
}

const fn is_artifact_syntax_range(line: &[u8], start: usize, end: usize) -> bool {
  if start >= end || end > line.len() {
    return false;
  }
  if !is_ascii_lowercase(line[start]) {
    return false;
  }
  let mut i = start + 1;
  while i < end {
    let b = line[i];
    if !(is_ascii_lowercase(b) || is_ascii_digit(b)) {
      return false;
    }
    i += 1;
  }
  true
}

impl TagSpan {
  /// Parses a coverage tag around the requirement marker starting at `marker`.
  #[must_use]
  pub const fn parse(line: &[u8], marker: usize) -> Option<Self> {
    if marker < 3 || marker > line.len() {
      return None;
    }
    if !(line[marker - 2] == b'-' && line[marker - 1] == b'>') {
      return None;
    }
    let arrow_start = marker - 2;
    let Some(open) = find_last_open_bracket(line, arrow_start) else {
      return None;
    };
    let artifact_start = open + 1;
    let artifact_end = arrow_start;
    if !is_artifact_syntax_range(line, artifact_start, artifact_end) {
      return None;
    }
    let Some(close) = find_close_bracket(line, marker) else {
      return None;
    };
    let Some(id) = RequirementIdSpan::parse_range(line, marker, close) else {
      return None;
    };
    Some(Self { artifact_start, artifact_end, name_start: id.name_start, name_end: id.name_end, revision: id.revision })
  }
}
