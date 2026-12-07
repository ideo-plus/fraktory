//! Why the decision finished.

/// Why [`super::decide`] finished.
#[derive(Clone, Copy)]
pub enum Reason {
  /// The run is not scheduled, so it goes on.
  NotScheduled,
  /// The previous scheduled run checked the same commit, so the scheduled run stops.
  Unchanged,
  /// Main moved since the previous scheduled run, or there is none, so the scheduled run goes on.
  Moved,
}

impl Reason {
  /// Whether the run goes on to the deep checks (`run=true`).
  #[must_use]
  pub const fn runs(self) -> bool {
    !matches!(self, Self::Unchanged)
  }
}
