use core::{fmt, num::NonZeroU64};

use super::decimal::{decimal_value, leading_digit_count};

/// 時間の長さ。値はミリ秒の NonZeroU64。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout(NonZeroU64);

/// `Timeout::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseTimeoutError {
  /// 入力が空文字だった。未設定は `Option<Timeout>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 量（先頭の ASCII の数字の並び）がない。符号、空白、単位で始まる入力。
  NotDecimal,
  /// 量の後ろに単位がない。
  MissingUnit,
  /// 量の後ろが、ms、s、m、h、d のどれとも完全には一致しない。
  UnknownUnit,
  /// 量が 0 だった。
  ZeroAmount,
  /// 量、またはミリ秒にした値が u64 を超える。
  Overflow,
}

impl Timeout {
  /// ミリ秒から作る。
  #[must_use]
  pub const fn new(millis: NonZeroU64) -> Self {
    Self(millis)
  }

  /// 「量 + 単位」から作る。量は1以上の10進整数（先頭の0は受け取る）、単位は ms、s、m、h、d の完全一致。
  ///
  /// # Errors
  ///
  /// 先の検査ほど優先して、空文字なら [`ParseTimeoutError::Empty`]、数字で始まらなければ
  /// [`ParseTimeoutError::NotDecimal`]、量の後ろが空なら [`ParseTimeoutError::MissingUnit`]、単位が表にないか余分な文字が
  /// 続けば [`ParseTimeoutError::UnknownUnit`]、量かミリ秒が u64 を超えれば [`ParseTimeoutError::Overflow`]、量が 0 なら
  /// [`ParseTimeoutError::ZeroAmount`] を返す。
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

  /// ミリ秒の値。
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

/// Timeout の単位。`parse` と `Display` だけが使う。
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

  /// 綴りの表。
  const fn name(self) -> &'static str {
    match self {
      | Self::Millisecond => "ms",
      | Self::Second => "s",
      | Self::Minute => "m",
      | Self::Hour => "h",
      | Self::Day => "d",
    }
  }

  /// 1単位のミリ秒の表。
  const fn millis(self) -> u64 {
    match self {
      | Self::Millisecond => 1,
      | Self::Second => 1_000,
      | Self::Minute => 60_000,
      | Self::Hour => 3_600_000,
      | Self::Day => 86_400_000,
    }
  }

  /// 量×単位→ミリ秒。u64 に収まれば Ok、収まらなければ Err(Overflow)。
  ///
  /// `NonZeroU64` を通らない u64 だけの関数に切り出しているのは、Lean（Aeneas）で証明する対象にするため。
  const fn millis_of(self, amount: u64) -> Result<u64, ParseTimeoutError> {
    match amount.checked_mul(self.millis()) {
      | Some(millis) => Ok(millis),
      | None => Err(ParseTimeoutError::Overflow),
    }
  }

  /// `millis` を割り切る中で一番大きい単位。どれでも割り切れなければ Millisecond。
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
