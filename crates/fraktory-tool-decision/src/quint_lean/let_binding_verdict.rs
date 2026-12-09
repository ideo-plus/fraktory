//! Verdict for a `let` binding inside an expression or action.

/// How a local `let` binding is handled during translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetBindingVerdict {
  /// Translate as a Lean `let` value binding (`val` or `pureval`).
  BindVal,
  /// Translate as an existential `nondet ... oneOf()` binding (inside actions only).
  BindNondet,
  /// Reject `nondet` outside an action.
  UnsupportedNondetOutsideAction,
  /// Reject local operator definitions (`def`, `puredef`, `action`, etc.).
  UnsupportedLetOperator,
}

impl LetBindingVerdict {
  /// Whether this `let` binding is supported in the given context.
  #[must_use]
  pub const fn is_supported(self) -> bool {
    matches!(self, Self::BindVal | Self::BindNondet)
  }
}
