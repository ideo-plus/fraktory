//! Verdict for calling one action from another action.

/// State arguments passed when one action invokes another action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionCallVerdict {
  /// Step calling step: pass `σ` and `σ'`.
  PassCurrentAndNext,
  /// Init calling init: pass `σ'` only.
  PassNextOnly,
  /// Any cross-mode or non-action call is rejected.
  ForbiddenMixedAction,
}

impl ActionCallVerdict {
  /// Whether the action call is allowed.
  #[must_use]
  pub const fn is_allowed(self) -> bool {
    matches!(self, Self::PassCurrentAndNext | Self::PassNextOnly)
  }
}
