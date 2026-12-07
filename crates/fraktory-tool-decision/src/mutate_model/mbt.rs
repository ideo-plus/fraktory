//! How the model-based test of a mutant ended.

use super::Mismatch;

/// How the model-based test (`cargo test` of the driver) of a mutant ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mbt {
  /// The test passed.
  Passed,
  /// The test failed, but its output names no divergence ([`super::MismatchAt::read`] found none).
  Unreadable,
  /// The test failed at the divergence.
  Diverged(Mismatch),
}
