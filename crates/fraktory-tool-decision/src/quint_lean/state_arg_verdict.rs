//! Verdict for passing a state argument when referencing a variable or definition.

/// Outcome of deciding which state argument a callee receives from a caller mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateArgVerdict {
  /// Callee is `pure` and takes no state argument.
  NoState,
  /// Pass the current state `σ`.
  PassCurrentState,
  /// Reading state is forbidden inside a `pure` definition.
  ForbiddenReadInPure,
  /// Reading the current state is forbidden inside `init`.
  ForbiddenReadInInit,
  /// Calling an `action` as a value expression is forbidden.
  ForbiddenActionAsExpr,
}

impl StateArgVerdict {
  /// Whether the access or call is allowed.
  #[must_use]
  pub const fn is_allowed(self) -> bool {
    matches!(self, Self::NoState | Self::PassCurrentState)
  }
}
