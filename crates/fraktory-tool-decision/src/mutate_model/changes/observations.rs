//! What has been observed so far.

/// What has been observed so far. `None` means not observed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observations {
  /// Whether the base names a commit.
  pub base_is_commit: Option<bool>,
  /// Whether a path changed from the base to `HEAD` is relevant.
  pub relevant_change: Option<bool>,
}

impl Observations {
  /// Nothing observed yet.
  pub const NONE: Self = Self { base_is_commit: None, relevant_change: None };
}
