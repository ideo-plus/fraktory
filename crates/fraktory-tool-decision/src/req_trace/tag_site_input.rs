//! Input facts for validating where a coverage tag sits in a source file.

use super::ArtifactKind;

/// Pure observations for the placement and syntactic site of one coverage tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagSiteInput {
  /// Parsed known artifact kind, or `None` when the tag names an unknown type.
  pub artifact: Option<ArtifactKind>,
  /// Whether the file path satisfies the placement rule for `artifact`.
  pub path_admitted: bool,
  /// Whether the tag sits in a standalone line comment (or in a non-Rust file).
  pub in_comment: bool,
  /// Whether the tag sits right before a running test function or MBT driver branch (for `utest`).
  pub on_running_test: bool,
  /// Whether the file is compiled by a Cargo test target (for `utest`).
  pub compiled_by_test_target: bool,
}

impl TagSiteInput {
  /// Constructs a `TagSiteInput`.
  #[must_use]
  pub const fn new(
    artifact: Option<ArtifactKind>,
    path_admitted: bool,
    in_comment: bool,
    on_running_test: bool,
    compiled_by_test_target: bool,
  ) -> Self {
    Self { artifact, path_admitted, in_comment, on_running_test, compiled_by_test_target }
  }
}
