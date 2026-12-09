//! Final verdict of `cargo xtask syn-check-guard`.

/// Verdict of the `syn-check:` suppression and base-commit rule guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynCheckGuardVerdict {
  /// Both suppression scan, head `syn-check`, and base `syn-check` passed.
  Pass,
  /// Suppression scan and head `syn-check` passed; base comparison was legitimately skipped.
  PassSkippedBase,
  /// Forbidden `syn-check:` suppression comment was detected.
  SuppressionForbidden,
  /// Current checkout failed `syn-check`.
  HeadViolations,
  /// Required base SHA was missing or all zeros for `pull_request` / `merge_group`.
  MissingBase,
  /// Resolved base commit could not be found in git history.
  MissingBaseCommit,
  /// Base commit did not contain `scripts/syn-check.sh`.
  MissingBaseScript,
  /// Base commit's `scripts/syn-check.sh` reported violations on the current `crates/`.
  BaseRuleViolations,
}

impl SynCheckGuardVerdict {
  /// Whether the guard passes and exits 0.
  #[must_use]
  pub const fn passes(self) -> bool {
    matches!(self, Self::Pass | Self::PassSkippedBase)
  }
}
