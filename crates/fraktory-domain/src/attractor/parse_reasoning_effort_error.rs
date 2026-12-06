/// Why `ReasoningEffort::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseReasoningEffortError {
  /// The input was empty.
  Empty,
  /// The input is not in the table of ReasoningEffort names.
  UnlistedName,
}
