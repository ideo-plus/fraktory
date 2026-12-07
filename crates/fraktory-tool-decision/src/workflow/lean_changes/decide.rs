//! The decision whether to run the Lean checks.

use super::{Need, Observations, Reason, Step};
use crate::mutate_model::changes::names_commit;

/// Decides the next step from the base commit ([`super::BaseSource`] picks it; it is empty when there is none) and
/// what has been observed so far.
///
/// A base that is empty, all zeros, or not a commit leaves nothing to compare with, so the Lean checks run.
#[must_use]
pub const fn decide(base: &[u8], observations: &Observations) -> Step {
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
