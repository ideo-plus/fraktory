//! Overall verdict for `cargo xtask check-thread-fix-commits`.

/// Aggregate decision for a full `check-thread-fix-commits` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckVerdict {
  /// Every resolved thread was read completely and every reply passed.
  Pass,
  /// At least one resolved thread had more replies than the GraphQL page limit (Fail Closed).
  FailUnreadReplies,
  /// At least one reply violated the fix-commit policy.
  FailViolations,
  /// GitHub API or git lookup failed (Fail Closed).
  FailApiError,
}

impl CheckVerdict {
  /// Whether the check passed.
  #[must_use]
  pub const fn passes(self) -> bool {
    matches!(self, Self::Pass)
  }

  /// Process exit code for the verdict (`0` pass, `1` policy violation, `2` API/system error).
  #[must_use]
  pub const fn exit_code(self) -> u8 {
    match self {
      | Self::Pass => 0,
      | Self::FailUnreadReplies | Self::FailViolations => 1,
      | Self::FailApiError => 2,
    }
  }
}
