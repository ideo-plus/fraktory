//! Queue state for GitHub Actions 1-running + 1-pending concurrency (`ci-push-main`).

/// Abstract state of the `ci-push-main` concurrency group (`cancel-in-progress: false`).
///
/// GitHub Actions allows at most one running workflow and at most one pending workflow in a concurrency group. When a
/// third push arrives while one is running and one is pending, the running workflow continues undisturbed and the
/// newest push replaces the pending workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushMainQueueState {
  /// Currently running workflow run identifier, if any.
  pub running: Option<u32>,
  /// Currently pending workflow run identifier, if any.
  pub pending: Option<u32>,
  /// Number of intermediate pending runs replaced by newer pushes.
  pub replaced_count: u32,
}

impl PushMainQueueState {
  /// An idle queue with no running or pending runs.
  pub const IDLE: Self = Self { running: None, pending: None, replaced_count: 0 };

  /// Constructs a queue state.
  #[must_use]
  pub const fn new(running: Option<u32>, pending: Option<u32>, replaced_count: u32) -> Self {
    Self { running, pending, replaced_count }
  }
}
