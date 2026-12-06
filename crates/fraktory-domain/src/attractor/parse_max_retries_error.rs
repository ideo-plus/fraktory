/// Why `MaxRetries::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMaxRetriesError {
  /// The input was empty. An unset value is `Option<MaxRetries>`; turning an empty string into `None` is the job of an
  /// outer layer.
  Empty,
  /// The input is not made of ASCII digits only (it contains a sign, a space, or a decimal point).
  NotDecimal,
  /// The input is made of digits only but exceeds the u32 maximum.
  Overflow,
}
