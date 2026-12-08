//! Verdict on a single ignored test occurrence.

/// Decision for a single `#[ignore]` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryVerdict {
  /// Permitted because its reason references open issue(s).
  AllowOpenIssue,
  /// Permitted because its free-form reason matches an entry in `docs/ignored-tests-allowlist.tsv`.
  AllowAllowlisted,
  /// Rejected because `#[ignore]` has no reason or an empty reason.
  RejectMissingReason,
  /// Rejected because at least one referenced issue is closed.
  RejectClosedIssue,
  /// Rejected because at least one referenced issue could not be verified (Fail Closed).
  RejectUnknownIssue,
  /// Rejected because a free-form reason without an issue reference is not in the allowlist.
  RejectUnlistedReason,
}

impl EntryVerdict {
  /// Whether this verdict allows the ignored test.
  #[must_use]
  pub const fn allows(self) -> bool {
    matches!(self, Self::AllowOpenIssue | Self::AllowAllowlisted)
  }
}
