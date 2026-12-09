//! Input facts for matching a site-valid coverage tag against the requirement table.

use super::RequirementStatus;

/// Pure observations for matching one site-valid coverage tag to its target requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagTargetInput {
  /// Whether a requirement with the tag's `<name>` exists.
  pub requirement_found: bool,
  /// Revision of the existing requirement (meaningful when `requirement_found` is `true`).
  pub requirement_revision: u32,
  /// Revision written in the coverage tag.
  pub tag_revision: u32,
  /// Whether the target requirement's `Needs:` list includes the tag's artifact type.
  pub requirement_needs_type: bool,
  /// Lifecycle status of the target requirement.
  pub requirement_status: RequirementStatus,
}

impl TagTargetInput {
  /// Constructs a `TagTargetInput`.
  #[must_use]
  pub const fn new(
    requirement_found: bool,
    requirement_revision: u32,
    tag_revision: u32,
    requirement_needs_type: bool,
    requirement_status: RequirementStatus,
  ) -> Self {
    Self { requirement_found, requirement_revision, tag_revision, requirement_needs_type, requirement_status }
  }
}
