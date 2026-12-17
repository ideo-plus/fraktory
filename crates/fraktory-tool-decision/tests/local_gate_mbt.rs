//! Checks the local gate decisions against `models/tooling/local_gate.qnt`.

use fraktory_tool_decision::local_gate::{
  evidence::{self, EvidenceInput, EvidenceOutcome, ExemptionParse},
  lean_audit::{self, AxiomKind, LeanAuditInput, LeanAuditOutcome},
  mode::decide_apalache_jobs,
  plan::is_prod_rust,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct LocalGateState {
  exemption_parse: String,
  evidence_prod_rust: bool,
  evidence_outcome: String,
  audit_axiom_kind: String,
  audit_axiom_allowed: bool,
  audit_outcome: String,
  parallel_jobs: i64,
}

#[derive(Default)]
struct LocalGateDriver {
  exemption_parse: String,
  evidence_prod_rust: bool,
  evidence_outcome: String,
  audit_axiom_kind: String,
  audit_axiom_allowed: bool,
  audit_outcome: String,
  parallel_jobs: i64,
}

impl State<LocalGateDriver> for LocalGateState {
  fn from_driver(driver: &LocalGateDriver) -> Result<Self> {
    Ok(Self {
      exemption_parse: driver.exemption_parse.clone(),
      evidence_prod_rust: driver.evidence_prod_rust,
      evidence_outcome: driver.evidence_outcome.clone(),
      audit_axiom_kind: driver.audit_axiom_kind.clone(),
      audit_axiom_allowed: driver.audit_axiom_allowed,
      audit_outcome: driver.audit_outcome.clone(),
      parallel_jobs: driver.parallel_jobs,
    })
  }
}

const fn parse_name(parsed: ExemptionParse) -> &'static str {
  match parsed {
    | ExemptionParse::NotDeclaration => "NotDeclaration",
    | ExemptionParse::Valid(_) => "Valid",
    | ExemptionParse::RejectedAeneasUnsupported => "RejectedAeneasUnsupported",
    | ExemptionParse::InvalidCategory => "InvalidCategory",
    | ExemptionParse::InvalidLocation => "InvalidLocation",
    | ExemptionParse::EmptyReason => "EmptyReason",
    | ExemptionParse::InvalidAltVerification => "InvalidAltVerification",
  }
}

const fn outcome_name(outcome: EvidenceOutcome) -> &'static str {
  match outcome {
    | EvidenceOutcome::NotRequired => "NotRequired",
    | EvidenceOutcome::Passed => "Passed",
    | EvidenceOutcome::RejectedInvalidExemption => "RejectedInvalidExemption",
    | EvidenceOutcome::RejectedUncovered => "RejectedUncovered",
  }
}

const fn axiom_kind_name(kind: AxiomKind) -> &'static str {
  match kind {
    | AxiomKind::Standard => "Standard",
    | AxiomKind::Sorry => "Sorry",
    | AxiomKind::CompilerTrust => "CompilerTrust",
    | AxiomKind::Custom => "Custom",
  }
}

const fn audit_outcome_name(outcome: LeanAuditOutcome) -> &'static str {
  match outcome {
    | LeanAuditOutcome::Passed => "Passed",
    | LeanAuditOutcome::RejectedParseError => "RejectedParseError",
    | LeanAuditOutcome::RejectedNoTheorems => "RejectedNoTheorems",
    | LeanAuditOutcome::RejectedSorry => "RejectedSorry",
    | LeanAuditOutcome::RejectedCompilerTrust => "RejectedCompilerTrust",
    | LeanAuditOutcome::RejectedCustomAxiom => "RejectedCustomAxiom",
  }
}

impl Driver for LocalGateDriver {
  type State = LocalGateState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => *self = Self::default(),
      checkExemption(category: String, loc_ok: bool, reason_ok: bool, alt_ok: bool) => {
        let loc = if loc_ok { "`crates/fraktory-domain/src/lib.rs:1`" } else { "`bad-location`" };
        let reason = if reason_ok { "OS I/O boundary" } else { "なし" };
        let alt = if alt_ok {
          if category == "concurrency-async" {
            "代替検証: `models/tooling/local_gate.qnt`"
          } else {
            "代替検証: `xtask/tests/local_gate.rs`"
          }
        } else {
          "代替検証: ``"
        };
        let line = format!("Lean 対象外: {category} | {loc} | {reason} | {alt}");
        self.exemption_parse = parse_name(evidence::parse_exemption_line(line.as_bytes())).to_owned();
      },
      checkEvidence(
        changed: Vec<String>,
        covered_by_verification: bool,
        has_valid_exemption: bool,
        has_invalid_exemption: bool
      ) => {
        self.evidence_prod_rust = changed.iter().any(|p| is_prod_rust(p.as_bytes(), 0, p.len()));
        let input = EvidenceInput {
          prod_rust_changed: self.evidence_prod_rust,
          covered_by_verification,
          has_valid_exemption,
          has_invalid_exemption,
        };
        self.evidence_outcome = outcome_name(evidence::decide(&input)).to_owned();
      },
      checkLeanAudit(
        axiom_name: String,
        allowlisted: bool,
        checked_theorems: i64,
        sorry_count: i64,
        compiler_trust_count: i64,
        custom_count: i64,
        parse_error: bool
      ) => {
        let kind = lean_audit::classify_axiom(axiom_name.as_bytes());
        self.audit_axiom_kind = axiom_kind_name(kind).to_owned();
        self.audit_axiom_allowed = lean_audit::is_axiom_allowed(kind, allowlisted);
        let input = LeanAuditInput {
          checked_theorems: u32::try_from(checked_theorems).map_err(|error| {
            anyhow::anyhow!("driver parse failed: action=checkLeanAudit checked_theorems={checked_theorems}: {error}")
          })?,
          sorry_count: u32::try_from(sorry_count)?,
          compiler_trust_count: u32::try_from(compiler_trust_count)?,
          disallowed_custom_count: u32::try_from(custom_count)?,
          parse_error,
        };
        self.audit_outcome = audit_outcome_name(lean_audit::decide(&input)).to_owned();
      },
      checkApalacheParallelism(github_actions: bool, requested_jobs: i64) => {
        let req = u8::try_from(requested_jobs).map_err(|error| {
          anyhow::anyhow!(
            "driver parse failed: action=checkApalacheParallelism requested_jobs={requested_jobs}: {error}"
          )
        })?;
        self.parallel_jobs = i64::from(decide_apalache_jobs(github_actions, req));
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/local_gate.qnt", max_samples = 32, max_steps = 32, seed = "42")]
fn local_gate_matches_model() -> impl Driver {
  LocalGateDriver::default()
}

#[quint_run(spec = "../../models/tooling/local_gate.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn local_gate_matches_model_with_random_seed() -> impl Driver {
  LocalGateDriver::default()
}
