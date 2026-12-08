//! Observed environment and tool availability for execution mode selection.

/// Environment and tool availability observed by the local gate entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeInput {
  /// Whether genuine GitHub Actions (`GITHUB_ACTIONS=true`) is active.
  pub github_actions: bool,
  /// Whether `CI` is set to a truthy value.
  pub ci_env_set: bool,
  /// Whether an internal guard or bypass environment variable was manually spoofed.
  pub guard_env_spoofed: bool,
  /// Whether `HQRC_LOCAL=1` is set.
  pub hqrc_local: bool,
  /// Whether `--phase1` (Rust/fast phase only, e.g. inside Spark or a Mac fallback slot) was requested.
  pub phase1_only: bool,
  /// Whether `HEAVY_QUEUE_HELD` is set by an enclosing `heavy-queue` ticket.
  pub heavy_queue_held: bool,
  /// Whether `heavy-queue-remote-check` is available.
  pub has_remote_check: bool,
  /// Whether `heavy-queue` is available.
  pub has_heavy_queue: bool,
  /// Whether the plan requires formal verification tools (Quint, Lean, or Veil).
  pub needs_formal_tools: bool,
  /// Whether all tools required by the plan are present.
  pub has_required_tools: bool,
}
