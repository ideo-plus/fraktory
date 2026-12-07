//! What has been observed about a gate so far.

use super::Run;

/// What has been observed about one gate so far. `None` means not observed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observations {
  /// Whether a changed file matches the rule of the gate.
  pub targets: Option<bool>,
  /// The red tests.
  pub red_tests: Option<Run>,
  /// Whether the failures of the red tests point at a changed file.
  pub failure_points_at_change: Option<bool>,
  /// `cargo fmt --check`.
  pub fmt: Option<Run>,
  /// clippy.
  pub clippy: Option<Run>,
  /// The tests.
  pub tests: Option<Run>,
  /// `mise run verify-model`.
  pub verify_model: Option<Run>,
  /// `mise run test-model`.
  pub test_model: Option<Run>,
  /// Whether `mise.toml` has the task `mutate-model`.
  pub mutate_model_task: Option<bool>,
  /// `mise run mutate-model`.
  pub mutate_model: Option<Run>,
  /// `mise run verify-lean`.
  pub verify_lean: Option<Run>,
  /// The exit code of `mise run mutants-diff` (`cargo-mutants`).
  pub mutants: Option<u32>,
  /// Whether `mutants.out/missed.txt` is not empty.
  pub missed_mutants: Option<bool>,
}

impl Observations {
  /// Nothing observed yet.
  pub const NONE: Self = Self {
    targets: None,
    red_tests: None,
    failure_points_at_change: None,
    fmt: None,
    clippy: None,
    tests: None,
    verify_model: None,
    test_model: None,
    mutate_model_task: None,
    mutate_model: None,
    verify_lean: None,
    mutants: None,
    missed_mutants: None,
  };
}
