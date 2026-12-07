//! The first divergence of the model-based test, resolved to the names of the definition.

/// The action and the item at which the model-based test diverged first. Each is the index of the name in the
/// definition (as in [`super::Expectation`]), or `None` when the definition has no such name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mismatch {
  /// The index of the action.
  pub action: Option<usize>,
  /// The index of the item.
  pub item: Option<usize>,
}
