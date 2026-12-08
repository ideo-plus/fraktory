//! One extracted same-repository closing issue reference.

/// A closing issue reference extracted from PR text outside code spans, fenced code blocks, and HTML comments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssueRefMatch {
  /// Referenced issue number (`N` in `#N` or `/issues/N`).
  pub issue_number: u64,
  /// Byte offset immediately after the matched reference.
  pub next_pos: usize,
}

impl IssueRefMatch {
  /// Creates a new [`IssueRefMatch`].
  #[must_use]
  pub const fn new(issue_number: u64, next_pos: usize) -> Self {
    Self { issue_number, next_pos }
  }
}
