//! What an event does to a workflow.

use super::{evaluate, Node, Outcome, Values, CAPACITY};

/// Decides what an event does to a workflow.
///
/// `subscribed` is the result of [`super::subscribed`]. `nodes` holds the `if:` expressions of the entry jobs, and
/// `entries` the index of the root node of each (a job without `if:` has a root that is the leaf `true`). The run
/// makes a job when an entry is truthy; a workflow without entry jobs makes none. Returns `None` when an entry is not
/// a node of the arena or the arena cannot be evaluated; an event that is not subscribed is [`Outcome::NoRun`] without
/// looking at the expressions.
#[must_use]
pub const fn decide(subscribed: bool, nodes: &[Node], entries: &[usize]) -> Option<Outcome> {
  if !subscribed {
    return Some(Outcome::NoRun);
  }
  if !entries_inside(entries, nodes.len()) {
    return None;
  }
  match evaluate(nodes) {
    | None => None,
    | Some(values) => {
      if any_truthy(&values, entries) {
        Some(Outcome::Evaluated)
      } else {
        Some(Outcome::Skipped)
      }
    },
  }
}

/// Whether every entry is below `len` and within the capacity of the arena.
const fn entries_inside(entries: &[usize], len: usize) -> bool {
  let mut index = 0;
  while index < entries.len() {
    if entries[index] >= len || entries[index] >= CAPACITY {
      return false;
    }
    index += 1;
  }
  true
}

/// Whether the value of an entry is truthy. An entry outside the capacity reads as not truthy; [`entries_inside`]
/// rules it out first.
const fn any_truthy(values: &Values, entries: &[usize]) -> bool {
  let mut index = 0;
  while index < entries.len() {
    let entry = entries[index];
    if entry < CAPACITY && values[entry].truthy() {
      return true;
    }
    index += 1;
  }
  false
}
