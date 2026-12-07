//! What the decision needs to observe next.

use super::{Check, TargetRule};

/// What [`super::decide`] needs to observe next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
  /// Whether a changed file matches the rule ([`TargetRule::any`] on the changed files).
  Targets(TargetRule),
  /// Run the check and record how it ended.
  Run(Check),
  /// Whether the failures in the log of the red tests point at a changed file ([`super::failure_points_at_change`]).
  FailurePointsAtChange,
  /// Whether `mise tasks ls` lists the task `mutate-model`.
  MutateModelTask,
  /// Run `mise run mutants-diff` on the diff and record its exit code.
  Mutants,
  /// Whether `mutants.out/missed.txt` is not empty.
  MissedMutants,
}
