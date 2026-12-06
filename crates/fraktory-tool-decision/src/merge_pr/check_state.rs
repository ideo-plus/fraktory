//! The state of one required check.

use super::Bucket;

/// The state of one required check, summarised from the buckets that `gh pr checks` reports under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
  /// The check has not reported yet, or one of its runs is still pending.
  NotFinished,
  /// Every run of the check finished, and one of them did not pass.
  Failed,
  /// The check has at least one run, and every run passed.
  Passed,
}

impl CheckState {
  /// Summarises the buckets of every run reported under the name of one required check.
  ///
  /// No run, or a pending run, is [`CheckState::NotFinished`]. Otherwise a run that did not pass is
  /// [`CheckState::Failed`], and only runs that passed is [`CheckState::Passed`].
  #[must_use]
  pub const fn of(buckets: &[Bucket]) -> Self {
    if buckets.is_empty() {
      return Self::NotFinished;
    }
    let mut failed = false;
    let mut index = 0;
    while index < buckets.len() {
      match buckets[index] {
        | Bucket::Pending => return Self::NotFinished,
        | Bucket::Other => failed = true,
        | Bucket::Pass => {},
      }
      index += 1;
    }
    if failed {
      Self::Failed
    } else {
      Self::Passed
    }
  }
}
// [impl->req~tool-merge-pr-total~1]
