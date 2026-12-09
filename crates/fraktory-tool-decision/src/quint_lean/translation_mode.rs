//! Translation state-threading mode for a Quint definition.

/// What state arguments a translated Lean definition takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranslationMode {
  /// `pure val` or `pure def`: takes no state.
  Pure,
  /// `val` or `def`: reads the current state `σ`.
  Read,
  /// An action reachable from `step`: takes current `σ` and next `σ'`.
  Step,
  /// An action reachable from `init`: takes only next `σ'`.
  Init,
}

impl TranslationMode {
  /// Whether this mode represents a transition action (`Init` or `Step`).
  #[must_use]
  pub const fn is_action(self) -> bool {
    matches!(self, Self::Step | Self::Init)
  }
}
