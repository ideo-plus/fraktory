//! How the model-based test of a mutant compares with the declaration.

/// How the model-based test of a mutant compares with what the mutant declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MbtVerdict {
  /// The test diverged first at the declared action and item.
  Matched,
  /// The test passed.
  Passed,
  /// The test failed, but its output names no divergence.
  Unreadable,
  /// The test diverged first at another action or item.
  Differs,
}
