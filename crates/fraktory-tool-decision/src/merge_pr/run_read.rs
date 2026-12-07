//! What one read of the re-evaluation run found.

use super::RunConclusion;

/// What one `gh run view` of the re-evaluation run found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRead {
  /// The run could not be read. Right after the dispatch, GitHub may not return the run yet (HTTP 404).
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
