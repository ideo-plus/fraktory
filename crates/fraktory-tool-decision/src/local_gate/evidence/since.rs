//! RFC3339 UTC timestamp validation and `--since` cutoff comparison.

use super::SinceVerdict;

const TIMESTAMP_LEN: usize = 20;

const fn is_digit(b: u8) -> bool {
  b >= b'0' && b <= b'9'
}

const fn two_digits(bytes: &[u8], i: usize) -> u8 {
  (bytes[i] - b'0') * 10 + (bytes[i + 1] - b'0')
}

/// Whether `bytes` is a valid `YYYY-MM-DDTHH:MM:SSZ` UTC timestamp.
#[must_use]
pub const fn is_rfc3339_utc(bytes: &[u8]) -> bool {
  if bytes.len() != TIMESTAMP_LEN {
    return false;
  }
  if bytes[4] != b'-'
    || bytes[7] != b'-'
    || bytes[10] != b'T'
    || bytes[13] != b':'
    || bytes[16] != b':'
    || bytes[19] != b'Z'
  {
    return false;
  }
  if !is_digit(bytes[0])
    || !is_digit(bytes[1])
    || !is_digit(bytes[2])
    || !is_digit(bytes[3])
    || !is_digit(bytes[5])
    || !is_digit(bytes[6])
    || !is_digit(bytes[8])
    || !is_digit(bytes[9])
    || !is_digit(bytes[11])
    || !is_digit(bytes[12])
    || !is_digit(bytes[14])
    || !is_digit(bytes[15])
    || !is_digit(bytes[17])
    || !is_digit(bytes[18])
  {
    return false;
  }
  let month = two_digits(bytes, 5);
  let day = two_digits(bytes, 8);
  let hour = two_digits(bytes, 11);
  let minute = two_digits(bytes, 14);
  let second = two_digits(bytes, 17);
  month >= 1 && month <= 12 && day >= 1 && day <= 31 && hour <= 23 && minute <= 59 && second <= 59
}

/// Compares `created_at` against `since` for `--since` grandfathering (Fail Closed on invalid timestamps).
#[must_use]
pub const fn check_since(created_at: &[u8], since: &[u8]) -> SinceVerdict {
  if !is_rfc3339_utc(created_at) || !is_rfc3339_utc(since) {
    return SinceVerdict::InvalidTimestamp;
  }
  let mut i = 0;
  while i < TIMESTAMP_LEN {
    if created_at[i] < since[i] {
      return SinceVerdict::Grandfathered;
    }
    if created_at[i] > since[i] {
      return SinceVerdict::Enforce;
    }
    i += 1;
  }
  SinceVerdict::Enforce
}
