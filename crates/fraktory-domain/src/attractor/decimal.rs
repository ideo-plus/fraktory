//! Decimal reading shared by `EdgeWeight`, `MaxRetries`, and `Timeout`.
//!
//! The code uses indexed `while` loops instead of iterators and explicit byte bounds instead of `u8::is_ascii_digit` so
//! that Aeneas can translate it without generating bodiless axioms.

/// Whether `byte` is an ASCII decimal digit (`'0'..='9'`).
const fn is_ascii_digit(byte: u8) -> bool {
  byte >= b'0' && byte <= b'9'
}

/// The number of leading ASCII digit bytes.
pub(super) const fn leading_digit_count(bytes: &[u8]) -> usize {
  let mut count = 0;
  while count < bytes.len() && is_ascii_digit(bytes[count]) {
    count += 1;
  }
  count
}

/// Reads the digit sequence `digits` as a decimal number. Returns `None` if a byte is not a digit or the value exceeds
/// `u64::MAX`.
///
/// The caller checks the syntax (digits only) first. A non-digit byte returns `None` so that no input can panic.
pub(super) fn decimal_value(digits: &[u8]) -> Option<u64> {
  let mut value: u64 = 0;
  let mut index = 0;
  while index < digits.len() {
    let byte = digits[index];
    if !is_ascii_digit(byte) {
      return None;
    }
    // 数字と確かめた後なので、引き算はあふれない。
    let digit = u64::from(byte - b'0');
    value = match value.checked_mul(10) {
      | Some(shifted) => match shifted.checked_add(digit) {
        | Some(next) => next,
        | None => return None,
      },
      | None => return None,
    };
    index += 1;
  }
  Some(value)
}
