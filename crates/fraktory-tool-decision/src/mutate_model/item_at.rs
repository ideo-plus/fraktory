//! The item of the first divergence, as it appears in the output.

use super::Span;

/// The item at which the model-based test diverged first, as it appears in the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAt {
  /// The driver failed to convert a value of the model (the item `parse`).
  Parse,
  /// The state field whose name the output holds at the span.
  Field(Span),
}
