//! Structured form-check result for a requirement statement.

/// Result of checking a requirement statement against the EARS form rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarsReport {
  /// Number of Japanese full stops outside inline code spans.
  pub full_stops: usize,
  /// Whether the statement fails the single-sentence rule (`full_stops != 1` or does not end with a full stop).
  pub not_one_sentence: bool,
  /// Whether the statement does not end with the required obligation suffix outside inline code spans.
  pub not_shall: bool,
  /// Whether the statement contains ASCII or fullwidth parentheses outside inline code spans.
  pub parenthetical: bool,
  /// Whether the opening clause before the topic marker mismatches the named EARS type.
  pub opening_mismatch: bool,
}

impl EarsReport {
  /// Whether the statement has no form problem.
  #[must_use]
  pub const fn is_valid(self) -> bool {
    !self.not_one_sentence && !self.not_shall && !self.parenthetical && !self.opening_mismatch
  }
}
