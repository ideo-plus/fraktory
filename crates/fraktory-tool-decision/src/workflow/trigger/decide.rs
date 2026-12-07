//! What an event does to a workflow.

use super::{evaluate, Node, Outcome, Values, CAPACITY};

/// Decides what an event does to a workflow.
///
/// `subscribed` is the result of [`super::subscribed`]. `nodes` holds the `if:` expressions of the entry jobs, and
/// `entries` the index of the root node of each (a job without `if:` has a root that is the leaf `true`). The run
/// makes a job when an entry is truthy; a workflow without entry jobs makes none. Returns `None` when the arena cannot be evaluated or an entry is not a node of
/// the arena; an event that is not subscribed is [`Outcome::NoRun`] without looking at the expressions.
#[must_use]
pub const fn decide(subscribed: bool, nodes: &[Node], entries: &[usize]) -> Option<Outcome> {
  if !subscribed {
    return Some(Outcome::NoRun);
  }
  match evaluate(nodes) {
    | None => None,
    | Some(values) => match any_truthy(&values, nodes.len(), entries) {
      | None => None,
      | Some(true) => Some(Outcome::Evaluated),
      | Some(false) => Some(Outcome::Skipped),
    },
  }
}

/// Whether the value of an entry is truthy. `None` when an entry is not below `len`.
const fn any_truthy(values: &Values, len: usize, entries: &[usize]) -> Option<bool> {
  let mut found = false;
  let mut index = 0;
  while index < entries.len() {
    let entry = entries[index];
    if entry >= len || entry >= CAPACITY {
      return None;
    }
    if values[entry].truthy() {
      found = true;
    }
    index += 1;
  }
  Some(found)
}
