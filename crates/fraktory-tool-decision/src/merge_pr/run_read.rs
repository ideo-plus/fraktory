//! What one read of the re-evaluation run found.

use super::RunConclusion;

/// What one `gh run view` of the re-evaluation run found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRead {
  /// GitHub does not return the run (HTTP 404). Right after the dispatch, the run may not be visible yet.
  NotFound,
  /// The run could not be read for another reason, such as authentication, permission, or a failure of `gh`.
  /// Waiting does not help.
  Unreadable,
  /// The run has not completed.
  InProgress,
  /// The run completed.
  Completed {
    /// The conclusion of the run.
    conclusion: RunConclusion,
    /// The creation time of the run is a UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`) that can be compared with comments.
    created_at_readable: bool,
  },
}
