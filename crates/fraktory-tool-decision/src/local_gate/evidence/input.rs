//! Observed inputs for formal verification evidence checks.

/// Observed verification coverage and exemption parsing results for a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceInput {
  /// Whether any production Rust file (`crates/*/src/**` or `tools/*/src/**`) changed.
  pub prod_rust_changed: bool,
  /// Whether all changed production Rust files are covered by Lean verification or `docs/lean-allowlist.tsv`.
  pub covered_by_verification: bool,
  /// Whether every uncovered changed production Rust file has a validated strict-4-category exemption.
  pub has_valid_exemption: bool,
  /// Whether any Lean exemption declaration failed validation.
  pub has_invalid_exemption: bool,
}
