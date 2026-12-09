use core::{fmt, num::NonZeroU64};

use super::{
  bytes::equal,
  decimal::{decimal_value, leading_digit_count},
  ParseTimeoutError,
};

const MS: &[u8] = b"ms";
const S: &[u8] = b"s";
const M: &[u8] = b"m";
const H: &[u8] = b"h";
const D: &[u8] = b"d";

/// A length of time. The value is a NonZeroU64 in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout(NonZeroU64);

impl Timeout {
  /// Creates a timeout from milliseconds.
  #[must_use]
  pub const fn new(millis: NonZeroU64) -> Self {
    Self(millis)
  }

  /// Parses "amount + unit" from raw bytes into positive milliseconds.
  ///
  /// The amount is a decimal integer of 1 or more (leading zeros are accepted), and the unit is exactly one of `ms`,
  /// `s`, `m`, `h`, or `d`.
  ///
  /// # Errors
  ///
  /// The checks run in this order, and the first failing one decides the error: [`ParseTimeoutError::Empty`] for an
  /// empty slice, [`ParseTimeoutError::NotDecimal`] when the input does not start with an ASCII digit,
  /// [`ParseTimeoutError::MissingUnit`] when nothing follows the amount, [`ParseTimeoutError::UnknownUnit`] when the
  /// unit is not in the table or extra characters follow it, [`ParseTimeoutError::Overflow`] when the amount or the
  /// milliseconds exceed `u64`, and [`ParseTimeoutError::ZeroAmount`] when the amount is 0.
  pub fn parse_millis_bytes(bytes: &[u8]) -> Result<u64, ParseTimeoutError> {
    if bytes.is_empty() {
      return Err(ParseTimeoutError::Empty);
    }
    let digit_count = leading_digit_count(bytes);
    if digit_count == 0 {
      return Err(ParseTimeoutError::NotDecimal);
    }
    let amount_digits = &bytes[..digit_count];
    let unit_name = &bytes[digit_count..];
    let unit = match TimeUnit::parse_bytes(unit_name) {
      | Ok(unit) => unit,
      | Err(error) => return Err(error),
    };
    let Some(amount) = decimal_value(amount_digits) else {
      return Err(ParseTimeoutError::Overflow);
    };
    let millis = match unit.millis_of(amount) {
      | Ok(millis) => millis,
      | Err(error) => return Err(error),
    };
    if millis == 0 {
      return Err(ParseTimeoutError::ZeroAmount);
    }
    Ok(millis)
  }

  /// Parses "amount + unit" from raw bytes into a [`Timeout`].
  ///
  /// # Errors
  ///
  /// Returns the same errors as [`Self::parse_millis_bytes`].
  pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseTimeoutError> {
    let millis = Self::parse_millis_bytes(bytes)?;
    NonZeroU64::new(millis).map(Self).ok_or(ParseTimeoutError::ZeroAmount)
  }

  /// Parses "amount + unit". The amount is a decimal integer of 1 or more (leading zeros are accepted), and the unit is
  /// exactly one of ms, s, m, h, or d.
  ///
  /// # Errors
  ///
  /// The checks run in this order, and the first failing one decides the error: [`ParseTimeoutError::Empty`] for an
  /// empty string, [`ParseTimeoutError::NotDecimal`] when the input does not start with a digit,
  /// [`ParseTimeoutError::MissingUnit`] when nothing follows the amount, [`ParseTimeoutError::UnknownUnit`] when the
  /// unit is not in the table or extra characters follow it, [`ParseTimeoutError::Overflow`] when the amount or the
  /// milliseconds exceed u64, and [`ParseTimeoutError::ZeroAmount`] when the amount is 0.
  pub fn parse(text: &str) -> Result<Self, ParseTimeoutError> {
    Self::parse_bytes(text.as_bytes())
  }

  /// The value in milliseconds.
  #[must_use]
  pub const fn millis(self) -> NonZeroU64 {
    self.0
  }
}

impl fmt::Display for Timeout {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let millis = self.0.get();
    let unit = TimeUnit::largest_dividing(millis);
    write!(f, "{}{}", millis / unit.millis(), unit.name())
  }
}

/// A Timeout unit. Only `parse` and `Display` use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeUnit {
  Millisecond,
  Second,
  Minute,
  Hour,
  Day,
}

impl TimeUnit {
  /// Parses a unit spelling from raw bytes.
  const fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseTimeoutError> {
    if bytes.is_empty() {
      return Err(ParseTimeoutError::MissingUnit);
    }
    if equal(bytes, MS) {
      Ok(Self::Millisecond)
    } else if equal(bytes, S) {
      Ok(Self::Second)
    } else if equal(bytes, M) {
      Ok(Self::Minute)
    } else if equal(bytes, H) {
      Ok(Self::Hour)
    } else if equal(bytes, D) {
      Ok(Self::Day)
    } else {
      Err(ParseTimeoutError::UnknownUnit)
    }
  }

  /// The spelling table.
  const fn name(self) -> &'static str {
    match self {
      | Self::Millisecond => "ms",
      | Self::Second => "s",
      | Self::Minute => "m",
      | Self::Hour => "h",
      | Self::Day => "d",
    }
  }

  /// The table of milliseconds per unit.
  const fn millis(self) -> u64 {
    match self {
      | Self::Millisecond => 1,
      | Self::Second => 1_000,
      | Self::Minute => 60_000,
      | Self::Hour => 3_600_000,
      | Self::Day => 86_400_000,
    }
  }

  /// Amount times unit, in milliseconds. Returns Ok if the result fits in u64, and Err(Overflow) otherwise.
  ///
  /// This is a separate u64-only function that does not go through `NonZeroU64`, so that Lean (Aeneas) can prove it.
  const fn millis_of(self, amount: u64) -> Result<u64, ParseTimeoutError> {
    match amount.checked_mul(self.millis()) {
      | Some(millis) => Ok(millis),
      | None => Err(ParseTimeoutError::Overflow),
    }
  }

  /// The largest unit that divides `millis`. Millisecond if no other unit divides it.
  // Aeneas が外部 axiom にせず直接変換できるよう剰余演算を使う。
  #[allow(clippy::manual_is_multiple_of)]
  const fn largest_dividing(millis: u64) -> Self {
    if millis % Self::Day.millis() == 0 {
      Self::Day
    } else if millis % Self::Hour.millis() == 0 {
      Self::Hour
    } else if millis % Self::Minute.millis() == 0 {
      Self::Minute
    } else if millis % Self::Second.millis() == 0 {
      Self::Second
    } else {
      Self::Millisecond
    }
  }
}
// [impl->req~attractor-timeout-syntax~2]
// [impl->req~attractor-timeout-millis~1]
// [impl->req~attractor-timeout-overflow~1]
// [impl->req~attractor-timeout-display~2]
