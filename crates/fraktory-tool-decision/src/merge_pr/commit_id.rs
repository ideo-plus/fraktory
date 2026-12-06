//! A commit id.

/// A commit id: the 20 bytes of a SHA-1 object name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitId(pub [u8; 20]);

impl CommitId {
  /// Whether both ids name the same commit.
  ///
  /// The bytes are compared one by one in a `while` loop, because the standard equality of arrays becomes a bodiless
  /// declaration (an axiom) in Aeneas.
  #[must_use]
  pub const fn same(self, other: Self) -> bool {
    let mut index = 0;
    while index < self.0.len() {
      if self.0[index] != other.0[index] {
        return false;
      }
      index += 1;
    }
    true
  }
}
// [impl->req~tool-merge-pr-head-pin~1]
