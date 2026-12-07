//! A node of an expression.

/// A node of an `if:` expression in an arena. A child is the index of an earlier node of the same arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Node {
  /// A literal, or a property of the event already read by the caller.
  Leaf(super::Value),
  /// `!child`: `true` when the child is not truthy.
  Not(usize),
  /// `left && right`: the left value when it is not truthy, the right value otherwise.
  And(usize, usize),
  /// `left || right`: the left value when it is truthy, the right value otherwise.
  Or(usize, usize),
  /// `left == right`.
  Equal(usize, usize),
  /// `left != right`.
  NotEqual(usize, usize),
}
