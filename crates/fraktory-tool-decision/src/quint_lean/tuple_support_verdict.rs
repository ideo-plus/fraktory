//! Verdict for translating a Quint tuple arity to Lean.

/// How a Quint tuple with `len` elements is represented in Lean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupleSupportVerdict {
  /// Empty tuple maps to `Unit` / `()`.
  Unit,
  /// Tuple of 2 or more elements maps to right-nested `Prod`.
  Product,
  /// 1-element tuple is unsupported.
  UnsupportedSingleton,
}

impl TupleSupportVerdict {
  /// Whether the tuple arity is supported by the translator.
  #[must_use]
  pub const fn is_supported(self) -> bool {
    matches!(self, Self::Unit | Self::Product)
  }
}
