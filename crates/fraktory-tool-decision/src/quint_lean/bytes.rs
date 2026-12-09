//! Byte-slice matching helpers for Quint-to-Lean translation decisions.

/// Whether `b` is an ASCII alphabetic letter (`A`..=`Z` or `a`..=`z`).
#[must_use]
pub(crate) const fn is_ascii_alphabetic(b: u8) -> bool {
  (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z')
}

/// Whether `b` is an ASCII alphanumeric character (`A`..=`Z`, `a`..=`z`, or `0`..=`9`).
#[must_use]
pub(crate) const fn is_ascii_alphanumeric(b: u8) -> bool {
  is_ascii_alphabetic(b) || (b >= b'0' && b <= b'9')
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
