//! Overall outcome of `cargo xtask bug-pr-mbt judge`.

/// Aggregate outcome for a pull request or merge group evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BugPrOutcome {
  /// All closed bug issues satisfied shift-left validation.
  Pass,
  /// Evaluation was skipped cleanly (non-bug PR, grandfathered, or unsupported event).
  Skip,
  /// One or more closed bug issues failed shift-left validation.
  FailShiftLeft,
  /// Fail Closed because `--since` or `created_at` was invalid.
  FailInvalidTimestamp,
  /// Fail Closed because GitHub metadata could not be read completely.
  FailApiError,
}

impl BugPrOutcome {
  /// Maps the outcome to the CLI process exit code (`0` for pass/skip, `1` for policy failure, `2` for Fail Closed).
  #[must_use]
  pub const fn exit_code(self) -> u8 {
    match self {
      | Self::Pass | Self::Skip => 0,
      | Self::FailShiftLeft => 1,
      | Self::FailInvalidTimestamp | Self::FailApiError => 2,
    }
  }
}
