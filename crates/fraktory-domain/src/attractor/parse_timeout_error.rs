/// Why `Timeout::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseTimeoutError {
  /// The input was empty. An unset value is `Option<Timeout>`; turning an empty string into `None` is the job of an
  /// outer layer.
  Empty,
  /// The amount (the leading run of ASCII digits) is missing: the input starts with a sign, a space, or a unit.
  NotDecimal,
  /// No unit follows the amount.
  MissingUnit,
  /// The text after the amount is not exactly one of ms, s, m, h, or d.
  UnknownUnit,
  /// The amount was 0.
  ZeroAmount,
  /// The amount, or the value in milliseconds, exceeds u64.
  Overflow,
}
