//! The values of the nodes of an arena.

use super::{Node, Value};

/// The most nodes that an arena may hold.
pub const CAPACITY: usize = 64;

/// The values of the nodes of an arena, by index. The entries after the last node are [`Value::Undefined`].
pub type Values = [Value; CAPACITY];

/// Computes the value of every node of `nodes`, the earlier nodes first.
///
/// Returns `None` when the arena is empty, holds more than [`CAPACITY`] nodes, or has a node whose child is not an
/// earlier node.
#[must_use]
pub const fn evaluate(nodes: &[Node]) -> Option<Values> {
  if nodes.is_empty() || nodes.len() > CAPACITY || !ordered(nodes) {
    return None;
  }
  let mut values = [Value::Undefined; CAPACITY];
  let mut index = 0;
  while index < nodes.len() {
    values[index] = value_of(nodes[index], &values, index);
    index += 1;
  }
  Some(values)
}

/// Whether every child refers to an earlier node.
const fn ordered(nodes: &[Node]) -> bool {
  let mut index = 0;
  while index < nodes.len() {
    if !children_before(nodes[index], index) {
      return false;
    }
    index += 1;
  }
  true
}

const fn children_before(node: Node, index: usize) -> bool {
  match node {
    | Node::Leaf(_) => true,
    | Node::Not(child) => child < index,
    | Node::And(left, right) | Node::Or(left, right) | Node::Equal(left, right) | Node::NotEqual(left, right) => {
      left < index && right < index
    },
  }
}

/// The value of `node` at `index`, from the values of the nodes before it.
const fn value_of(node: Node, values: &Values, index: usize) -> Value {
  match node {
    | Node::Leaf(value) => value,
    | Node::Not(child) => Value::Bool(!at(values, child, index).truthy()),
    | Node::And(left, right) => {
      let left = at(values, left, index);
      if left.truthy() {
        at(values, right, index)
      } else {
        left
      }
    },
    | Node::Or(left, right) => {
      let left = at(values, left, index);
      if left.truthy() {
        left
      } else {
        at(values, right, index)
      }
    },
    | Node::Equal(left, right) => Value::Bool(at(values, left, index).same(at(values, right, index))),
    | Node::NotEqual(left, right) => Value::Bool(!at(values, left, index).same(at(values, right, index))),
  }
}

/// The value of the earlier node `child`. A child that is not before `index` reads as `undefined`; [`ordered`] rules
/// it out before any node is computed.
const fn at(values: &Values, child: usize, index: usize) -> Value {
  if child < index && child < CAPACITY {
    values[child]
  } else {
    Value::Undefined
  }
}
