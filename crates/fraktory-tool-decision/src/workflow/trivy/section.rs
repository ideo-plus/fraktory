//! The part of a Trivy result that a finding comes from.

/// The part of a Trivy result (`.Results[]`) that a finding comes from.
#[derive(Clone, Copy)]
pub enum Section {
  /// `.Vulnerabilities[]`, counted by `.VulnerabilityID`.
  Vulnerability,
  /// `.Misconfigurations[]`, counted by `.ID` when `.Status` is `FAIL`.
  Misconfiguration,
  /// `.Secrets[]`, counted by `.RuleID`.
  Secret,
}
