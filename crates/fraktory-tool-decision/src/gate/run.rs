//! How a check command ended.

/// How a check command ended: by its exit code, as `if command; then` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
  /// The command exited with 0.
  Passed,
  /// The command exited with anything else, or could not start.
  Failed,
}
