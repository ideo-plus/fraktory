//! The verdict on one mutant.

use super::MbtVerdict;

/// The verdict of [`super::judge`] on one mutant. The caller renders each part that does not match as a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
  /// Whether the violated invariants equal the declared ones, counting repeats.
  pub invariants_match: bool,
  /// How the model-based test compares with the declaration.
  pub mbt: MbtVerdict,
}

impl Verdict {
  /// Whether the mutant counts as rejected: both the invariants and the model-based test match the declaration.
  #[must_use]
  pub const fn rejected(self) -> bool {
    self.invariants_match || matches!(self.mbt, MbtVerdict::Matched)
  }
}
