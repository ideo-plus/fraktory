//! Verdict for expected invariant truth value on a state in an ITF trace.

/// How an invariant should be checked on one state of a Quint ITF trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItfInvariantVerdict {
  /// Emit a theorem asserting the invariant holds (and is defined if partial).
  ExpectTrue,
  /// Emit a theorem asserting the invariant does not hold (and is defined if partial).
  ExpectFalse,
  /// A non-last state is missing its Boolean recorder in the next state.
  MissingRecorder,
  /// The last state has no recorder and `invariants_hold_at_end` is false, so skip.
  SkipLastState,
}

impl ItfInvariantVerdict {
  /// Whether a Lean check theorem is emitted for this state.
  #[must_use]
  pub const fn emits_check(self) -> bool {
    matches!(self, Self::ExpectTrue | Self::ExpectFalse)
  }
}
