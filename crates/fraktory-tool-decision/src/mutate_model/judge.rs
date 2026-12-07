//! The verdict on one mutant.

use super::{Expectation, Mbt, MbtVerdict, Verdict};

/// Judges one mutant from what was observed and what it declares.
///
/// `violated` and `declared` count, for each invariant of the definition in order, how many times it was violated (0
/// or 1) and how many times the mutant declares it. Comparing the counts compares the two lists as sorted lists, so a
/// declaration that repeats an invariant never matches.
#[must_use]
pub const fn judge(violated: &[u32], declared: &[u32], mbt: Mbt, expectation: Expectation) -> Verdict {
  Verdict { invariants_match: same_counts(violated, declared), mbt: mbt_verdict(mbt, expectation) }
}

const fn same_counts(left: &[u32], right: &[u32]) -> bool {
  if left.len() != right.len() {
    return false;
  }
  let mut index = 0;
  while index < left.len() {
    if left[index] != right[index] {
      return false;
    }
    index += 1;
  }
  true
}

const fn mbt_verdict(mbt: Mbt, expectation: Expectation) -> MbtVerdict {
  match mbt {
    | Mbt::Passed => MbtVerdict::Passed,
    | Mbt::Unreadable => MbtVerdict::Unreadable,
    | Mbt::Diverged(mismatch) => {
      if names(mismatch.action, expectation.action) && names(mismatch.item, expectation.item) {
        MbtVerdict::Matched
      } else {
        MbtVerdict::Differs
      }
    },
  }
}

const fn names(observed: Option<usize>, declared: usize) -> bool {
  match observed {
    | Some(index) => index == declared,
    | None => false,
  }
}
