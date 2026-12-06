use core::{fmt, num::NonZeroU64};

use super::{
  decimal::{decimal_value, leading_digit_count},
  ParseTimeoutError,
};

/// A length of time. The value is a NonZeroU64 in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout(NonZeroU64);

impl Timeout {
  /// Creates a timeout from milliseconds.
  #[must_use]
  pub const fn new(millis: NonZeroU64) -> Self {
    Self(millis)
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
    let bytes = text.as_bytes();
    if bytes.is_empty() {
      return Err(ParseTimeoutError::Empty);
    }
    let digit_count = leading_digit_count(bytes);
    if digit_count == 0 {
      return Err(ParseTimeoutError::NotDecimal);
    }
    // digit_count は長さ以下なので、切り分けはパニックしない。
    let (amount_digits, unit_name) = bytes.split_at(digit_count);
    if unit_name.is_empty() {
      return Err(ParseTimeoutError::MissingUnit);
    }
    let unit = TimeUnit::ALL
      .into_iter()
      .find(|unit| unit.name().as_bytes() == unit_name)
      .ok_or(ParseTimeoutError::UnknownUnit)?;
    let amount = decimal_value(amount_digits).ok_or(ParseTimeoutError::Overflow)?;
    let millis = unit.millis_of(amount)?;
    NonZeroU64::new(millis).map(Self).ok_or(ParseTimeoutError::ZeroAmount)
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
  const ALL: [Self; 5] = [Self::Millisecond, Self::Second, Self::Minute, Self::Hour, Self::Day];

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
  const fn largest_dividing(millis: u64) -> Self {
    if millis.is_multiple_of(Self::Day.millis()) {
      Self::Day
    } else if millis.is_multiple_of(Self::Hour.millis()) {
      Self::Hour
    } else if millis.is_multiple_of(Self::Minute.millis()) {
      Self::Minute
    } else if millis.is_multiple_of(Self::Second.millis()) {
      Self::Second
    } else {
      Self::Millisecond
    }
  }
}
// [impl->req~attractor-timeout-syntax~1]
// [impl->req~attractor-timeout-millis~1]
// [impl->req~attractor-timeout-overflow~1]
// [impl->req~attractor-timeout-display~1]
