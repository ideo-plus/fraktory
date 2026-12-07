//! What an event does to a workflow.

/// What an event does to a workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
  /// GitHub makes no run: the workflow does not subscribe to the event.
  NoRun,
  /// GitHub makes a run, but every entry job is skipped by its `if:`.
  Skipped,
  /// GitHub makes a run with an entry job, which evaluates the event.
  Evaluated,
}
