//! What the decision asks the caller to do next.

use super::{Need, Reason};

/// What [`super::decide`] asks the caller to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
  /// Stop and report the reason. Its [`super::Outcome`] is [`Reason::outcome`].
  Finish(Reason),
  /// Observe the named thing, record it, and decide again.
  Observe(Need),
}
