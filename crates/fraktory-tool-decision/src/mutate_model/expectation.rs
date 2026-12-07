//! What a mutant declares about the model-based test.

/// The action and the item at which a mutant declares that the model-based test diverges first.
///
/// Both are indices that the caller gives to the names of the definition: `action` into its actions, and `item` into
/// its state fields followed by `parse` with repeats dropped, so that two indices are equal exactly when the names are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expectation {
  /// The index of the action.
  pub action: usize,
  /// The index of the item.
  pub item: usize,
}

impl Expectation {
  /// The control of the self check that declares another item: the first item that differs from the declared one.
  ///
  /// The first item is 0, so the control declares 0, or 1 when the mutant declares 0. When the definition has only one
  /// item, 1 names no item, and no divergence matches it.
  #[must_use]
  pub const fn other_item(self) -> Self {
    Self { action: self.action, item: if self.item == 0 { 1 } else { 0 } }
  }
}
