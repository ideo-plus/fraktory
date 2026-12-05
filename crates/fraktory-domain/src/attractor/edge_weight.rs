use core::fmt;

use super::decimal::{decimal_value, leading_digit_count};

/// Edge の重み（i64）。大きいほど優先する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EdgeWeight(i64);

/// `EdgeWeight::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseEdgeWeightError {
  /// 入力が空文字だった。未設定は `Option<EdgeWeight>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 符号（`+` か `-`、高々1つ）と1つ以上の ASCII の数字の並び、になっていない。
  NotDecimal,
  /// 10進整数としては正しいが、i64 の範囲（-9223372036854775808..=9223372036854775807）の外。
  OutOfRange,
}

impl EdgeWeight {
  /// i64 の値から作る。
  #[must_use]
  pub const fn new(value: i64) -> Self {
    Self(value)
  }

  /// 符号つきの10進整数から作る。符号は先頭の `+` か `-` を1つだけ受け取り、先頭の0も受け取る（`-007` は -7）。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseEdgeWeightError::Empty`]、符号と数字の並びになっていなければ（空白、小数点、符号の重複など）
  /// [`ParseEdgeWeightError::NotDecimal`]、i64 の範囲の外なら [`ParseEdgeWeightError::OutOfRange`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseEdgeWeightError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
      return Err(ParseEdgeWeightError::Empty);
    }
    // 分岐ごとに別の切れ端を返す形は Aeneas が変換できない（分岐の合流で借用を合わせられない）。
    // 符号の長さだけを分岐で決め、切り分けは1か所で行う。
    let negative = bytes[0] == b'-';
    let sign_length = if negative || bytes[0] == b'+' { 1 } else { 0 };
    let (_, magnitude) = bytes.split_at(sign_length);
    if magnitude.is_empty() || leading_digit_count(magnitude) != magnitude.len() {
      return Err(ParseEdgeWeightError::NotDecimal);
    }
    let Some(unsigned) = decimal_value(magnitude) else {
      return Err(ParseEdgeWeightError::OutOfRange);
    };
    if negative {
      return match 0_i64.checked_sub_unsigned(unsigned) {
        | Some(value) => Ok(Self(value)),
        | None => Err(ParseEdgeWeightError::OutOfRange),
      };
    }
    match i64::try_from(unsigned) {
      | Ok(value) => Ok(Self(value)),
      | Err(_) => Err(ParseEdgeWeightError::OutOfRange),
    }
  }
}

impl fmt::Display for EdgeWeight {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}
