//! Outcome of comparing a PR creation timestamp against a `--since` cutoff.

/// Decision for `--since` grandfathering in `formal-evidence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinceVerdict {
  /// The creation timestamp is strictly earlier than `since` and is grandfathered.
  Grandfathered,
  /// The creation timestamp is at or after `since`, so enforcement is required.
  Enforce,
  /// Either timestamp is missing or not a valid `YYYY-MM-DDTHH:MM:SSZ` UTC timestamp.
  InvalidTimestamp,
}
