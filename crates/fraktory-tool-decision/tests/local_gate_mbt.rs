//! Checks the rules of the reference model `models/tooling/local_gate.qnt` against `local_gate::plan`,
//! `local_gate::mode`, and `local_gate::evidence`.

use fraktory_tool_decision::local_gate::{
  evidence::{self, EvidenceInput, EvidenceOutcome, ExemptionParse},
  lean_audit::{self, AxiomKind, LeanAuditInput, LeanAuditOutcome},
  mode::{self, ExecutionMode, ModeInput, ParallelismDecision, RejectReason},
  plan::{self, is_lean_relevant, is_prod_rust, is_quint_relevant, is_veil_relevant},
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct LocalGateState {
  plan_quint_relevant: bool,
  plan_lean_relevant: bool,
  plan_veil_relevant: bool,
  plan_prod_rust: bool,
  plan_rust_fast: bool,
  plan_quint_check: bool,
  plan_mbt: bool,
  plan_quint_verify: bool,
  plan_lean_check_generated: bool,
  plan_lean_build: bool,
  plan_veil: bool,
  plan_formal_evidence: bool,
  mode_result: String,
  exemption_parse: String,
  evidence_outcome: String,
  audit_axiom_kind: String,
  audit_axiom_allowed: bool,
  audit_outcome: String,
  parallel_result: String,
  parallel_jobs: i64,
}

#[derive(Default)]
struct LocalGateDriver {
  plan_quint_relevant: bool,
  plan_lean_relevant: bool,
  plan_veil_relevant: bool,
  plan_prod_rust: bool,
  plan_rust_fast: bool,
  plan_quint_check: bool,
  plan_mbt: bool,
  plan_quint_verify: bool,
  plan_lean_check_generated: bool,
  plan_lean_build: bool,
  plan_veil: bool,
  plan_formal_evidence: bool,
  mode_result: String,
  exemption_parse: String,
  evidence_outcome: String,
  audit_axiom_kind: String,
  audit_axiom_allowed: bool,
  audit_outcome: String,
  parallel_result: String,
  parallel_jobs: i64,
}

impl State<LocalGateDriver> for LocalGateState {
  fn from_driver(driver: &LocalGateDriver) -> Result<Self> {
    Ok(Self {
      plan_quint_relevant: driver.plan_quint_relevant,
      plan_lean_relevant: driver.plan_lean_relevant,
      plan_veil_relevant: driver.plan_veil_relevant,
      plan_prod_rust: driver.plan_prod_rust,
      plan_rust_fast: driver.plan_rust_fast,
      plan_quint_check: driver.plan_quint_check,
      plan_mbt: driver.plan_mbt,
      plan_quint_verify: driver.plan_quint_verify,
      plan_lean_check_generated: driver.plan_lean_check_generated,
      plan_lean_build: driver.plan_lean_build,
      plan_veil: driver.plan_veil,
      plan_formal_evidence: driver.plan_formal_evidence,
      mode_result: driver.mode_result.clone(),
      exemption_parse: driver.exemption_parse.clone(),
      evidence_outcome: driver.evidence_outcome.clone(),
      audit_axiom_kind: driver.audit_axiom_kind.clone(),
      audit_axiom_allowed: driver.audit_axiom_allowed,
      audit_outcome: driver.audit_outcome.clone(),
      parallel_result: driver.parallel_result.clone(),
      parallel_jobs: driver.parallel_jobs,
    })
  }
}

const fn mode_name(mode: ExecutionMode) -> &'static str {
  match mode {
    | ExecutionMode::DirectCi => "DirectCi",
    | ExecutionMode::Phase1Direct => "Phase1Direct",
    | ExecutionMode::Phase1HeavyQueue => "Phase1HeavyQueue",
    | ExecutionMode::HostOrchestrateSpark => "HostOrchestrateSpark",
    | ExecutionMode::HostOrchestrateLocal => "HostOrchestrateLocal",
    | ExecutionMode::Reject(RejectReason::SpoofedCi) => "Reject:SpoofedCi",
    | ExecutionMode::Reject(RejectReason::SpoofedGuardEnv) => "Reject:SpoofedGuardEnv",
    | ExecutionMode::Reject(RejectReason::NestedHeavyQueue) => "Reject:NestedHeavyQueue",
    | ExecutionMode::Reject(RejectReason::MissingHeavyQueue) => "Reject:MissingHeavyQueue",
    | ExecutionMode::Reject(RejectReason::MissingFormalTools) => "Reject:MissingFormalTools",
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

const fn parallelism_result_name(decision: ParallelismDecision) -> (&'static str, i64) {
  match decision {
    | ParallelismDecision::Jobs(jobs) => ("Jobs", jobs as i64),
    | ParallelismDecision::Reject(RejectReason::SpoofedCi) => ("Reject:SpoofedCi", 0),
    | ParallelismDecision::Reject(RejectReason::SpoofedGuardEnv) => ("Reject:SpoofedGuardEnv", 0),
    | ParallelismDecision::Reject(RejectReason::NestedHeavyQueue) => ("Reject:NestedHeavyQueue", 0),
    | ParallelismDecision::Reject(RejectReason::MissingHeavyQueue) => ("Reject:MissingHeavyQueue", 0),
    | ParallelismDecision::Reject(RejectReason::MissingFormalTools) => ("Reject:MissingFormalTools", 0),
  }
}

impl Driver for LocalGateDriver {
  type State = LocalGateState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => *self = Self::default(),
      decidePlan(changed: Vec<String>, run_all: bool, pre_push: bool) => {
        let listing: Vec<u8> = changed.iter().flat_map(|path| path.bytes().chain([0])).collect();
        self.plan_quint_relevant = changed.iter().any(|p| is_quint_relevant(p.as_bytes(), 0, p.len()));
        self.plan_lean_relevant = changed.iter().any(|p| is_lean_relevant(p.as_bytes(), 0, p.len()));
        self.plan_veil_relevant = changed.iter().any(|p| is_veil_relevant(p.as_bytes(), 0, p.len()));
        self.plan_prod_rust = changed.iter().any(|p| is_prod_rust(p.as_bytes(), 0, p.len()));
        let planned = plan::decide(&listing, run_all, pre_push);
        self.plan_rust_fast = planned.rust_fast;
        self.plan_quint_check = planned.quint_check;
        self.plan_mbt = planned.mbt;
        self.plan_quint_verify = planned.quint_verify;
        self.plan_lean_check_generated = planned.lean_check_generated;
        self.plan_lean_build = planned.lean_build;
        self.plan_veil = planned.veil;
        self.plan_formal_evidence = planned.formal_evidence;
      },
      checkMode(
        github_actions: bool,
        ci_env_set: bool,
        guard_env_spoofed: bool,
        hqrc_local: bool,
        phase1_only: bool,
        heavy_queue_held: bool,
        has_remote_check: bool,
        has_heavy_queue: bool,
        needs_formal_tools: bool,
        has_required_tools: bool
      ) => {
        let input = ModeInput {
          github_actions,
          ci_env_set,
          guard_env_spoofed,
          hqrc_local,
          phase1_only,
          heavy_queue_held,
          has_remote_check,
          has_heavy_queue,
          needs_formal_tools,
          has_required_tools,
        };
        self.mode_result = mode_name(mode::decide(&input)).to_owned();
      },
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
        prod_rust_changed: bool,
        covered_by_verification: bool,
        has_valid_exemption: bool,
        has_invalid_exemption: bool
      ) => {
        let input = EvidenceInput {
          prod_rust_changed,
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
      checkApalacheParallelism(
        github_actions: bool,
        ci_env_set: bool,
        guard_env_spoofed: bool,
        requested_jobs: i64
      ) => {
        let req = u8::try_from(requested_jobs).map_err(|error| {
          anyhow::anyhow!(
            "driver parse failed: action=checkApalacheParallelism requested_jobs={requested_jobs}: {error}"
          )
        })?;
        let decision = mode::decide_apalache_jobs(github_actions, ci_env_set, guard_env_spoofed, req);
        let (result, jobs) = parallelism_result_name(decision);
        self.parallel_result = result.to_owned();
        self.parallel_jobs = jobs;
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
