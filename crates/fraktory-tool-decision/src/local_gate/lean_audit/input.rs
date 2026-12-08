//! Aggregated audit observations for `lean-audit`.

/// Counts collected from auditing Lean proof modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeanAuditInput {
  /// Number of theorems checked.
  pub checked_theorems: u32,
  /// Number of `sorryAx` occurrences observed.
  pub sorry_count: u32,
  /// Number of `Lean.ofReduceBool` or `Lean.trustCompiler` occurrences observed.
  pub compiler_trust_count: u32,
  /// Number of non-allowlisted custom axioms observed (declared or depended on).
  pub disallowed_custom_count: u32,
  /// Whether the Lean audit output could not be parsed cleanly.
  pub parse_error: bool,
}
