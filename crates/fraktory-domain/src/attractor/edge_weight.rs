use core::fmt;

use super::{
  decimal::{decimal_value, leading_digit_count},
  ParseEdgeWeightError,
};

/// The weight of an edge (i64). A larger weight has a higher priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EdgeWeight(i64);

impl EdgeWeight {
  /// Creates a weight from an i64 value.
  #[must_use]
  pub const fn new(value: i64) -> Self {
    Self(value)
  }

  /// Parses a signed decimal integer. Accepts at most one leading `+` or `-`, and accepts leading zeros (`-007` is -7).
  ///
  /// # Errors
  ///
  /// Returns [`ParseEdgeWeightError::Empty`] for an empty string, [`ParseEdgeWeightError::NotDecimal`] when the input
  /// is not a sign and digits (a space, a decimal point, a repeated sign, and so on), and
  /// [`ParseEdgeWeightError::OutOfRange`] when the value is outside the i64 range.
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
// [impl->req~attractor-edge-weight-syntax~1]
// [impl->req~attractor-edge-weight-order~1]
