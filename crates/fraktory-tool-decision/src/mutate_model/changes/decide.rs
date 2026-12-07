//! The decision whether to run the mutation testing.

use super::{Need, Observations, Reason, Step};
use crate::gate::holds_at;

const PULL_REQUEST: &[u8] = b"pull_request";
const MERGE_GROUP: &[u8] = b"merge_group";

/// Decides the next step from the event name, the base commit, and what has been observed so far.
///
/// Only `pull_request` and `merge_group` look at the changes. A base that is empty, all zeros, or not a commit leaves
/// nothing to compare with, so the mutation testing runs.
#[must_use]
pub const fn decide(event: &[u8], base: &[u8], observations: &Observations) -> Step {
  if !same(event, PULL_REQUEST) && !same(event, MERGE_GROUP) {
    return Step::Finish(Reason::EventAlwaysRuns);
  }
  if !names_commit(base) {
    return Step::Finish(Reason::NoBase);
  }
  match observations.base_is_commit {
    | None => return Step::Observe(Need::BaseIsCommit),
    | Some(false) => return Step::Finish(Reason::NoBase),
    | Some(true) => {},
  }
  match observations.relevant_change {
    | None => Step::Observe(Need::RelevantChange),
    | Some(true) => Step::Finish(Reason::Changed),
    | Some(false) => Step::Finish(Reason::Unchanged),
  }
}

const fn same(text: &[u8], expected: &[u8]) -> bool {
  text.len() == expected.len() && holds_at(text, 0, expected)
}

/// Whether the base may name a commit: it is not empty and not all zeros (`^0+$`, the base of a new branch).
pub(crate) const fn names_commit(base: &[u8]) -> bool {
  let mut index = 0;
  while index < base.len() {
    if base[index] != b'0' {
      return true;
    }
    index += 1;
  }
  false
}
