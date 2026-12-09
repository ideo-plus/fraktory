//! Byte-slice matching helpers for requirement tracing decisions.

/// Whether `b` is an ASCII lowercase letter (`a`..=`z`).
#[must_use]
pub(crate) const fn is_ascii_lowercase(b: u8) -> bool {
  b >= b'a' && b <= b'z'
}

/// Whether `b` is an ASCII uppercase letter (`A`..=`Z`).
#[must_use]
pub(crate) const fn is_ascii_uppercase(b: u8) -> bool {
  b >= b'A' && b <= b'Z'
}

/// Whether `b` is an ASCII decimal digit (`0`..=`9`).
#[must_use]
pub(crate) const fn is_ascii_digit(b: u8) -> bool {
  b >= b'0' && b <= b'9'
}

/// Whether `left` and `right` hold the exact same bytes.
#[must_use]
pub(crate) const fn equal(left: &[u8], right: &[u8]) -> bool {
  if left.len() != right.len() {
    return false;
  }
  let mut index = 0;
  while index < left.len() {
    if left[index] != right[index] {
      return false;
    }
    index += 1;
  }
  true
}

/// Whether `haystack` starts with `needle` at `offset`.
#[must_use]
pub(crate) const fn matches_at(haystack: &[u8], offset: usize, needle: &[u8]) -> bool {
  if offset > haystack.len() || haystack.len() - offset < needle.len() {
    return false;
  }
  let mut i = 0;
  while i < needle.len() {
    if haystack[offset + i] != needle[i] {
      return false;
    }
    i += 1;
  }
  true
}

/// Whether `haystack[start..end]` ends with `suffix`.
#[must_use]
pub(crate) const fn ends_with_range(haystack: &[u8], start: usize, end: usize, suffix: &[u8]) -> bool {
  if start > end || end > haystack.len() || end - start < suffix.len() {
    return false;
  }
  matches_at(haystack, end - suffix.len(), suffix)
}
