//! Verdict for matching a site-valid coverage tag against its target requirement.

/// Outcome of matching a coverage tag against the requirement registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagTargetVerdict {
  /// The tag validly covers the target requirement for its artifact type.
  Covers,
  /// No requirement with the tag's name exists.
  OrphanedMissing,
  /// A requirement with the same name exists, but its revision differs from the tag's revision.
  OrphanedRevisionMismatch,
  /// The requirement's `Needs:` list does not include the tag's artifact type.
  Unwanted,
  /// The target requirement is still `Status: draft`.
  DraftTarget,
}

impl TagTargetVerdict {
  /// Whether the tag counts as valid coverage.
  #[must_use]
  pub const fn covers(self) -> bool {
    matches!(self, Self::Covers)
  }
}
