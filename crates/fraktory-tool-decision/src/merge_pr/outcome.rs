//! The result word that `merge-pr.sh` prints.

/// The result word that `merge-pr.sh` prints on standard output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
  /// The pull request was merged (or, with `--dry-run`, every check before the merge passed).
  Success,
  /// Auto-merge was enabled or the pull request entered the merge queue. The merge has not finished yet.
  PartialSuccess,
  /// Something is not finished yet. The workflow waits and runs the step again.
  Retry,
  /// The pull request must not be merged, or the merge was refused.
  Fail,
}
