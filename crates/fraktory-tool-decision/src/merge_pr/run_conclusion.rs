//! The conclusion of the re-evaluation run.

/// The conclusion of the re-evaluation run of `review-thread-resolution.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunConclusion {
  /// `success`: no unanswered review comment.
  Success,
  /// `failure`: an unanswered review comment, or the run failed.
  Failure,
  /// Any other conclusion, such as `cancelled`.
  Other,
}
