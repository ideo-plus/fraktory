//! Verdict for validating where a coverage tag sits in a source file.

/// Outcome of validating the placement and site of one coverage tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSiteVerdict {
  /// The tag site is valid and may be matched against requirements.
  Valid,
  /// The tag names an unknown artifact type.
  UnknownType,
  /// The tag sits in a file not admitted for its artifact type.
  Misplaced,
  /// The tag is not in a standalone line comment.
  NotInComment,
  /// A `utest` tag does not sit immediately before a running test or MBT driver branch.
  NotOnRunningTest,
  /// A `utest` tag sits in a file not compiled by any test target.
  NotCompiledByTestTarget,
}

impl TagSiteVerdict {
  /// Whether the tag site passed all site checks.
  #[must_use]
  pub const fn is_valid(self) -> bool {
    matches!(self, Self::Valid)
  }
}
