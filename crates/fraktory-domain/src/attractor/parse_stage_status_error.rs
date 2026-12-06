/// Why `StageStatus::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseStageStatusError {
  /// The input was empty.
  Empty,
  /// The input is not in the table of StageStatus names.
  UnlistedName,
}
