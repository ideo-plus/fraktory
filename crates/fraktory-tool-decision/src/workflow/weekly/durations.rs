//! How the summary of the Veil check splits the time.

/// The seconds of the Veil check: the whole step, the build of the Veil workspace (until the model checker starts),
/// and the model checker. `None` is `n/a` in the summary.
#[derive(Clone, Copy)]
pub struct Durations {
  /// From the start to the end. `None` only when the difference does not fit an `i64`.
  pub total: Option<i64>,
  /// From the start until the model checker started. `None` when the log never said that it started.
  pub build: Option<i64>,
  /// From the start of the model checker to the end. `None` when the log never said that it started.
  pub check: Option<i64>,
}

impl Durations {
  /// Splits the time from the epoch seconds of the start, of the line that said the model checker started (if any),
  /// and of the end. A clock that went back gives negative seconds, as the shell arithmetic of the former step did.
  #[must_use]
  pub const fn of(start: i64, checker_start: Option<i64>, end: i64) -> Self {
    let total = end.checked_sub(start);
    match checker_start {
      | None => Self { total, build: None, check: None },
      | Some(checker_start) => {
        Self { total, build: checker_start.checked_sub(start), check: end.checked_sub(checker_start) }
      },
    }
  }
}
