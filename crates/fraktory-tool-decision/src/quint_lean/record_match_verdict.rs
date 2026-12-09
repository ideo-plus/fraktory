//! Verdict for resolving an anonymous Quint record type against declared record types.

/// Result of matching a structural record type against declared records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordMatchVerdict {
  /// Exactly one declared record matches the field set.
  Unique,
  /// No declared record matches.
  Undeclared,
  /// Two or more declared records share the same field set.
  Ambiguous,
}

impl RecordMatchVerdict {
  /// Whether the record resolved uniquely.
  #[must_use]
  pub const fn is_unique(self) -> bool {
    matches!(self, Self::Unique)
  }
}
