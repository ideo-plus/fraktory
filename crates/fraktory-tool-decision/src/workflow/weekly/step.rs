//! What the decision asks the caller to do next.

use super::Reason;

/// What [`super::decide`] asks the caller to do next.
#[derive(Clone, Copy)]
pub enum Step {
  /// Stop and report the reason. Whether the run goes on is [`Reason::runs`].
  Finish(Reason),
  /// Read the head commit of the previous completed scheduled run (empty when there is none), and decide again.
  ObservePrevious,
}
