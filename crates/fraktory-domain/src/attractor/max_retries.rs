use core::fmt;

use super::decimal::{decimal_value, leading_digit_count};

/// 最初の実行に加えて試す回数（u32）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxRetries(u32);

/// `MaxRetries::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMaxRetriesError {
  /// 入力が空文字だった。未設定は `Option<MaxRetries>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// ASCII の数字だけの並びではない（符号、空白、小数点を含む）。
  NotDecimal,
  /// 数字だけの並びだが、u32 の上限を超える。
  Overflow,
}

impl MaxRetries {
  /// 試す回数から作る。
  #[must_use]
  pub const fn new(value: u32) -> Self {
    Self(value)
  }

  /// ASCII の数字だけの10進表記から作る。先頭の0は受け取る（`007` は 7）。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseMaxRetriesError::Empty`]、数字でない文字（符号、空白、小数点など）を含めば
  /// [`ParseMaxRetriesError::NotDecimal`]、u32 の上限を超えれば [`ParseMaxRetriesError::Overflow`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseMaxRetriesError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
      return Err(ParseMaxRetriesError::Empty);
    }
    if leading_digit_count(bytes) != bytes.len() {
      return Err(ParseMaxRetriesError::NotDecimal);
    }
    match decimal_value(bytes) {
      | Some(value) => u32::try_from(value).map(Self).map_err(|_| ParseMaxRetriesError::Overflow),
      | None => Err(ParseMaxRetriesError::Overflow),
    }
  }

  /// 最初の実行を含めた総実行回数（試す回数 + 1）。u32::MAX でも 4294967296 を返し、桁あふれしない。
  #[must_use]
  pub fn total_attempts(self) -> u64 {
    u64::from(self.0) + 1
  }
}

impl fmt::Display for MaxRetries {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}
