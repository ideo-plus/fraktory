//! Overall verdict of the ignored-tests audit.

/// Final verdict of `cargo xtask check-ignored-tests`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditVerdict {
  /// Every ignored test is permitted, no allowlist entry is stale, and no API failure occurred.
  Pass,
  /// Fail Closed because GitHub API resolution failed.
  FailApiError,
  /// One or more ignored tests violated the reason policy.
  FailRejectedEntries,
  /// One or more allowlist entries no longer match any ignored test (stale allowlist).
  FailStaleAllowlist,
  /// Both rejected ignored tests and stale allowlist entries were found.
  FailRejectedAndStale,
}

impl AuditVerdict {
  /// Whether the overall audit passes.
  #[must_use]
  pub const fn passes(self) -> bool {
    matches!(self, Self::Pass)
  }
}
