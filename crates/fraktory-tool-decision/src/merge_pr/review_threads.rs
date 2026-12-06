//! The review threads of the pull request.

/// The review threads of the pull request, counted from the first page of 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviewThreads {
  /// The number of review threads.
  pub total: u64,
  /// The number of unresolved review threads on the first page.
  pub unresolved: u64,
}
