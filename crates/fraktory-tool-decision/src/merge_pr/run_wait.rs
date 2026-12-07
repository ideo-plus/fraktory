//! Whether to read the re-evaluation run again.

use super::{Reevaluation, RunRead};

/// What the caller does after one read of the re-evaluation run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunWait {
  /// Wait for the poll interval and read the run again.
  ReadAgain,
  /// Stop waiting. The re-evaluation is this.
  Finish(Reevaluation),
}

impl RunWait {
  /// Decides from one read of the run, made `elapsed_seconds` after the dispatch, whether to read it again.
  ///
  /// A completed run finishes with its conclusion, and a run that cannot be read for a reason other than HTTP 404
  /// finishes at once as [`Reevaluation::RunUnreadable`]. A run that GitHub does not return yet (HTTP 404, as right
  /// after the dispatch) and a run in progress are read again before the deadline (`timeout_seconds` after the
  /// dispatch). At the deadline, the first is [`Reevaluation::RunUnreadable`] and the second is
  /// [`Reevaluation::TimedOut`].
  #[must_use]
  pub const fn after(read: RunRead, elapsed_seconds: u64, timeout_seconds: u64) -> Self {
    match read {
      | RunRead::Completed { conclusion, created_at_readable } => {
        Self::Finish(Reevaluation::Completed { conclusion, created_at_readable })
      },
      | RunRead::Unreadable => Self::Finish(Reevaluation::RunUnreadable),
      | RunRead::NotFound => {
        if elapsed_seconds >= timeout_seconds {
          Self::Finish(Reevaluation::RunUnreadable)
        } else {
          Self::ReadAgain
        }
      },
      | RunRead::InProgress => {
        if elapsed_seconds >= timeout_seconds {
          Self::Finish(Reevaluation::TimedOut)
        } else {
          Self::ReadAgain
        }
      },
    }
  }
}
