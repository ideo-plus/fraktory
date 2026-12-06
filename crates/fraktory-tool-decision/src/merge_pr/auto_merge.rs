//! What `gh pr merge --auto` did.

/// What `gh pr merge --auto` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoMerge {
  /// `--auto` was refused (as in a repository without auto-merge). The caller falls back to a plain merge.
  Rejected,
  /// `--auto` was accepted. The flags are the state of the pull request read right after it.
  Accepted {
    /// The pull request is merged.
    merged: bool,
    /// The pull request is in the merge queue.
    in_queue: bool,
    /// Auto-merge is enabled on the pull request.
    auto_merge_enabled: bool,
  },
}
