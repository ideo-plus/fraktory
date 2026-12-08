//! Byte-level parser for Lean exemption declarations.

use super::{ExemptionKind, ExemptionParse, ExemptionRecord};

// UTF-8 bytes for "Lean 対象外:", "代替検証:", and "なし" (written as explicit byte arrays for Aeneas).
const PREFIX: &[u8] = &[b'L', b'e', b'a', b'n', b' ', 0xe5, 0xaf, 0xbe, 0xe8, 0xb1, 0xa1, 0xe5, 0xa4, 0x96, b':'];
const ALT_PREFIX: &[u8] = &[0xe4, 0xbb, 0xa3, 0xe6, 0x9b, 0xbf, 0xe6, 0xa4, 0x9c, 0xe8, 0xa8, 0xbc, b':'];
const NASHI: &[u8] = &[0xe3, 0x81, 0xaa, 0xe3, 0x81, 0x97];

const fn is_space(byte: u8) -> bool {
  byte == b' ' || byte == b'\t' || byte == b'\r'
}

const fn trim(bytes: &[u8], mut start: usize, mut end: usize) -> (usize, usize) {
  while start < end && is_space(bytes[start]) {
    start += 1;
  }
  while end > start && is_space(bytes[end - 1]) {
    end -= 1;
  }
  (start, end)
}

const fn strip_backticks(bytes: &[u8], start: usize, end: usize) -> (usize, usize) {
  let (s, e) = trim(bytes, start, end);
  if e - s >= 2 && bytes[s] == b'`' && bytes[e - 1] == b'`' {
    trim(bytes, s + 1, e - 1)
  } else {
    (s, e)
  }
}

const fn slice_eq(bytes: &[u8], start: usize, end: usize, expected: &[u8]) -> bool {
  if start > end || end > bytes.len() || end - start != expected.len() {
    return false;
  }
  let mut i = 0;
  while i < expected.len() {
    if bytes[start + i] != expected[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn slice_starts_with(bytes: &[u8], start: usize, end: usize, prefix: &[u8]) -> bool {
  if start > end || end > bytes.len() || end - start < prefix.len() {
    return false;
  }
  let mut i = 0;
  while i < prefix.len() {
    if bytes[start + i] != prefix[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn slice_ends_with(bytes: &[u8], start: usize, end: usize, suffix: &[u8]) -> bool {
  if start > end || end > bytes.len() || end - start < suffix.len() {
    return false;
  }
  let base = end - suffix.len();
  let mut i = 0;
  while i < suffix.len() {
    if bytes[base + i] != suffix[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn slice_contains(bytes: &[u8], start: usize, end: usize, needle: &[u8]) -> bool {
  if start > end || end > bytes.len() || needle.is_empty() || end - start < needle.len() {
    return false;
  }
  let mut pos = start;
  while end - pos >= needle.len() {
    if slice_starts_with(bytes, pos, end, needle) {
      return true;
    }
    pos += 1;
  }
  false
}

const fn find_byte(bytes: &[u8], start: usize, end: usize, target: u8) -> Option<usize> {
  let mut i = start;
  while i < end {
    if bytes[i] == target {
      return Some(i);
    }
    i += 1;
  }
  None
}

const fn rfind_byte(bytes: &[u8], start: usize, end: usize, target: u8) -> Option<usize> {
  let mut i = end;
  while i > start {
    i -= 1;
    if bytes[i] == target {
      return Some(i);
    }
  }
  None
}

const fn has_valid_rel_path_bytes(bytes: &[u8], start: usize, end: usize) -> bool {
  let mut i = start;
  while i < end {
    if is_space(bytes[i]) {
      return false;
    }
    if i + 1 < end && bytes[i] == b'.' && bytes[i + 1] == b'.' {
      return false;
    }
    i += 1;
  }
  true
}

const fn is_valid_rel_path(bytes: &[u8], start: usize, end: usize) -> bool {
  if start >= end || end > bytes.len() {
    return false;
  }
  if bytes[start] == b'/' || slice_eq(bytes, start, end, b"-") || slice_eq(bytes, start, end, NASHI) {
    return false;
  }
  has_valid_rel_path_bytes(bytes, start, end)
}

const fn is_positive_line_number(bytes: &[u8], start: usize, end: usize) -> bool {
  if start >= end || end > bytes.len() {
    return false;
  }
  let mut has_non_zero = false;
  let mut i = start;
  while i < end {
    let b = bytes[i];
    if b < b'0' || b > b'9' {
      return false;
    }
    if b != b'0' {
      has_non_zero = true;
    }
    i += 1;
  }
  has_non_zero
}

const fn is_placeholder_reason(bytes: &[u8], start: usize, end: usize) -> bool {
  start >= end
    || slice_eq(bytes, start, end, NASHI)
    || slice_eq(bytes, start, end, b"-")
    || slice_eq(bytes, start, end, b"N/A")
    || slice_eq(bytes, start, end, b"n/a")
    || slice_eq(bytes, start, end, b"none")
    || slice_eq(bytes, start, end, b"None")
}

const fn strip_bullet(line: &[u8], start: usize, end: usize) -> usize {
  if end - start >= 2 && (line[start] == b'-' || line[start] == b'*') && line[start + 1] == b' ' {
    let (s, _) = trim(line, start + 2, end);
    s
  } else {
    start
  }
}

const fn parse_category(line: &[u8], cat_s: usize, cat_e: usize) -> Option<ExemptionKind> {
  if slice_eq(line, cat_s, cat_e, b"concurrency-async") {
    Some(ExemptionKind::ConcurrencyAsync)
  } else if slice_eq(line, cat_s, cat_e, b"ffi-unsafe-io") {
    Some(ExemptionKind::FfiUnsafeIo)
  } else if slice_eq(line, cat_s, cat_e, b"ci-docs-non-decider") {
    Some(ExemptionKind::CiDocsNonDecider)
  } else if slice_eq(line, cat_s, cat_e, b"thin-delegation-only") {
    Some(ExemptionKind::ThinDelegationOnly)
  } else {
    None
  }
}

/// Parses a single line for a strict 4-category Lean exemption declaration.
///
/// The declaration prefix and alternative verification label are defined in `docs/lean-verification.md`.
#[must_use]
pub const fn parse_exemption_line(line: &[u8]) -> ExemptionParse {
  let (trimmed_start, end) = trim(line, 0, line.len());
  let start = strip_bullet(line, trimmed_start, end);
  if !slice_starts_with(line, start, end, PREFIX) {
    return ExemptionParse::NotDeclaration;
  }
  let body_start = start + PREFIX.len();

  let Some(bar1) = find_byte(line, body_start, end, b'|') else {
    let (cat_s, cat_e) = trim(line, body_start, end);
    if slice_eq(line, cat_s, cat_e, b"aeneas-unsupported") {
      return ExemptionParse::RejectedAeneasUnsupported;
    }
    return ExemptionParse::InvalidCategory;
  };
  let (cat_s, cat_e) = trim(line, body_start, bar1);
  let Some(kind) = parse_category(line, cat_s, cat_e) else {
    if slice_eq(line, cat_s, cat_e, b"aeneas-unsupported") {
      return ExemptionParse::RejectedAeneasUnsupported;
    }
    return ExemptionParse::InvalidCategory;
  };

  let Some(bar2) = find_byte(line, bar1 + 1, end, b'|') else {
    return ExemptionParse::InvalidLocation;
  };
  let (loc_s, loc_e) = strip_backticks(line, bar1 + 1, bar2);
  let Some(colon) = rfind_byte(line, loc_s, loc_e, b':') else {
    return ExemptionParse::InvalidLocation;
  };
  if !is_valid_rel_path(line, loc_s, colon) || !is_positive_line_number(line, colon + 1, loc_e) {
    return ExemptionParse::InvalidLocation;
  }

  let Some(bar3) = find_byte(line, bar2 + 1, end, b'|') else {
    return ExemptionParse::EmptyReason;
  };
  let (reason_s, reason_e) = trim(line, bar2 + 1, bar3);
  if is_placeholder_reason(line, reason_s, reason_e) {
    return ExemptionParse::EmptyReason;
  }

  let (alt_field_s, alt_field_e) = trim(line, bar3 + 1, end);
  if !slice_starts_with(line, alt_field_s, alt_field_e, ALT_PREFIX) {
    return ExemptionParse::InvalidAltVerification;
  }
  let (alt_s, alt_e) = strip_backticks(line, alt_field_s + ALT_PREFIX.len(), alt_field_e);
  if !is_valid_rel_path(line, alt_s, alt_e) {
    return ExemptionParse::InvalidAltVerification;
  }
  if matches!(kind, ExemptionKind::ConcurrencyAsync)
    && !slice_ends_with(line, alt_s, alt_e, b".qnt")
    && !slice_ends_with(line, alt_s, alt_e, b"_mbt.rs")
    && !slice_contains(line, alt_s, alt_e, b"/tests/")
  {
    return ExemptionParse::InvalidAltVerification;
  }

  ExemptionParse::Valid(ExemptionRecord { kind, path_start: loc_s, path_end: colon, alt_start: alt_s, alt_end: alt_e })
}
