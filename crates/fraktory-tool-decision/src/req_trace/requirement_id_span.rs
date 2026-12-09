//! Parsed span and revision of an OpenFastTrace requirement identifier.

use super::bytes::{is_ascii_digit, is_ascii_lowercase};

/// Validated byte range of the name and numeric revision inside a requirement identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequirementIdSpan {
  /// Start byte offset of `<name>` within the input slice.
  pub name_start: usize,
  /// Exclusive end byte offset of `<name>` within the input slice.
  pub name_end: usize,
  /// Parsed revision number.
  pub revision: u32,
}

const fn is_name_byte(b: u8) -> bool {
  is_ascii_lowercase(b) || is_ascii_digit(b) || b == b'-'
}

const fn find_name_end(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
  if start >= end || end > bytes.len() || !is_ascii_lowercase(bytes[start]) {
    return None;
  }
  let mut sep = start;
  while sep < end && bytes[sep] != b'~' {
    if !is_name_byte(bytes[sep]) {
      return None;
    }
    sep += 1;
  }
  if sep >= end || sep == start {
    None
  } else {
    Some(sep)
  }
}

const fn parse_u32_range(bytes: &[u8], start: usize, end: usize) -> Option<u32> {
  if start >= end || end > bytes.len() {
    return None;
  }
  let mut acc: u32 = 0;
  let mut i = start;
  while i < end {
    let b = bytes[i];
    if !is_ascii_digit(b) {
      return None;
    }
    let digit = (b - b'0') as u32;
    let Some(shifted) = acc.checked_mul(10) else {
      return None;
    };
    let Some(next) = shifted.checked_add(digit) else {
      return None;
    };
    acc = next;
    i += 1;
  }
  Some(acc)
}

impl RequirementIdSpan {
  /// Parses a requirement identifier within `bytes[start..end]`.
  #[must_use]
  pub const fn parse_range(bytes: &[u8], start: usize, end: usize) -> Option<Self> {
    if start > end || end > bytes.len() || end - start < 7 {
      return None;
    }
    if !(bytes[start] == b'r' && bytes[start + 1] == b'e' && bytes[start + 2] == b'q' && bytes[start + 3] == b'~') {
      return None;
    }
    let name_start = start + 4;
    let Some(name_end) = find_name_end(bytes, name_start, end) else {
      return None;
    };
    let Some(revision) = parse_u32_range(bytes, name_end + 1, end) else {
      return None;
    };
    Some(Self { name_start, name_end, revision })
  }

  /// Parses a requirement identifier (`<marker><name>~<revision>`) with nothing before or after it.
  #[must_use]
  pub const fn parse(bytes: &[u8]) -> Option<Self> {
    Self::parse_range(bytes, 0, bytes.len())
  }
}
