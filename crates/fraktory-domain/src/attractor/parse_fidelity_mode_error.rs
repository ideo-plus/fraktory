/// Why `FidelityMode::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseFidelityModeError {
  /// The input was empty.
  Empty,
  /// The input is not in the table of FidelityMode names.
  UnlistedName,
}
