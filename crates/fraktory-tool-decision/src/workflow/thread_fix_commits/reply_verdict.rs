//! Verdict for one reply in a pull request review thread.

/// Decision for a single review-thread reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyVerdict {
  /// The reply is out of scope (unresolved thread, bot author, or does not claim a fix).
  Skip,
  /// The reply satisfies the fix-commit requirement (or is grandfathered before `REQUIRE_SHA_SINCE`).
  Pass,
  /// The reply cites at least one commit SHA not pushed before the PR head.
  FailUnpushedCommit,
  /// The reply claims a fix at or after `REQUIRE_SHA_SINCE` without citing a commit SHA.
  FailMissingSha,
  /// The reply claims a fix without a SHA and its timestamp or cutoff is invalid (Fail Closed).
  FailInvalidTimestamp,
}

impl ReplyVerdict {
  /// Whether this reply does not record a violation.
  #[must_use]
  pub const fn allows(self) -> bool {
    matches!(self, Self::Skip | Self::Pass)
  }
}
