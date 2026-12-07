//! Which ref the base of the diff comes from.

/// How many refs each kind of base candidate has, in the order that `gate.sh` looked at them: `refs/takt/base/*`,
/// `refs/remotes/origin/main`, `refs/heads/main`, and `refs/heads/takt/*-goal-<8 hex digits>`.
pub const CANDIDATE_KINDS: usize = 4;

/// Which ref the base of the diff comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseChoice {
  /// The one ref of the kind with this index. The base is its merge base with `HEAD`.
  Use(usize),
  /// The first kind that has refs has more than one. The gate stops instead of guessing.
  Ambiguous(usize),
  /// No kind has a ref.
  NotFound,
}

impl BaseChoice {
  /// Picks the first kind that has a ref. TAKT names the base of a task only by these refs.
  #[must_use]
  pub const fn of(counts: [usize; CANDIDATE_KINDS]) -> Self {
    let mut kind = 0;
    while kind < CANDIDATE_KINDS {
      if counts[kind] == 1 {
        return Self::Use(kind);
      }
      if counts[kind] > 1 {
        return Self::Ambiguous(kind);
      }
      kind += 1;
    }
    Self::NotFound
  }
}
