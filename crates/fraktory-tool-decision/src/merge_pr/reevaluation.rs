//! What dispatching and waiting for the re-evaluation run found.

use super::RunConclusion;

/// What dispatching `review-thread-resolution.yml` and waiting for its run found.
///
/// `Check unresolved comments` keeps its previous result until the workflow runs again, so the merge step dispatches
/// a fresh run and decides by that run's conclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reevaluation {
  /// The workflow could not be dispatched.
  DispatchFailed,
  /// The output of the dispatch did not name the run.
  RunUnidentified,
  /// The run could not be read while waiting for it.
  RunUnreadable,
  /// The run did not complete before the deadline.
  TimedOut,
  /// The run completed.
  Completed {
    /// The conclusion of the run.
    conclusion: RunConclusion,
    /// The creation time of the run is a UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`) that can be compared with comments.
    created_at_readable: bool,
  },
}
