//! The result word that `gate.sh` prints.

/// The result word that `gate.sh` prints on standard output, without a newline. TAKT and Attractor branch on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
  /// `SUCCESS`: the gate passed.
  Success,
  /// `PARTIAL_SUCCESS`: nothing failed, but not every check finished (a mutant timed out).
  PartialSuccess,
  /// `RETRY`: the step before the gate has to run again.
  Retry,
  /// `FAIL`: a check failed.
  Fail,
  /// `SKIPPED`: the changes hold nothing that the gate checks.
  Skipped,
}
