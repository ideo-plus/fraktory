//! Whether a run goes on to the deep checks.

use super::{Reason, Step};
use crate::workflow::equal;

const SCHEDULE: &[u8] = b"schedule";

/// Decides from the event name, the commit of the run (`$GITHUB_SHA`), and the head commit of the previous completed
/// scheduled run once it has been read (`None` before; empty when there is none).
///
/// Only a scheduled run reads the previous run. It stops when the previous run checked the same commit.
#[must_use]
pub const fn decide(event: &[u8], current: &[u8], previous: Option<&[u8]>) -> Step {
  if !equal(event, SCHEDULE) {
    return Step::Finish(Reason::NotScheduled);
  }
  match previous {
    | None => Step::ObservePrevious,
    | Some(previous) => {
      if equal(previous, current) {
        Step::Finish(Reason::Unchanged)
      } else {
        Step::Finish(Reason::Moved)
      }
    },
  }
}
