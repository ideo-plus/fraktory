/// Why `EdgeWeight::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseEdgeWeightError {
  /// The input was empty. An unset value is `Option<EdgeWeight>`; turning an empty string into `None` is the job of an
  /// outer layer.
  Empty,
  /// The input is not an optional sign (`+` or `-`, at most one) followed by one or more ASCII digits.
  NotDecimal,
  /// The input is a valid decimal integer outside the i64 range (-9223372036854775808..=9223372036854775807).
  OutOfRange,
}
