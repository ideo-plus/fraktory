//! Model-based tests for `models/tooling/workflow_gate_veil.qnt` (Wave 7: Fraktory CI Gate, Veil change detection,
//! and CI job selection).

use fraktory_tool_decision::workflow::{
  all_succeeded,
  ci_check::{self, CiJob, DispatchJobFilter},
  lean_changes::{Need, Observations, Reason, Step},
  veil_changes::{self, VeilBaseSource},
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct GateVeilState {
  veil_source: String,
  veil_relevant: bool,
  veil_run: bool,
  veil_reason: String,
  gate_passes: bool,
  ci_job_runs: bool,
}

#[derive(Default)]
struct GateVeilDriver {
  veil_source: String,
  veil_relevant: bool,
  veil_run: bool,
  veil_reason: String,
  gate_passes: bool,
  ci_job_runs: bool,
}

impl State<GateVeilDriver> for GateVeilState {
  fn from_driver(driver: &GateVeilDriver) -> Result<Self> {
    Ok(Self {
      veil_source: driver.veil_source.clone(),
      veil_relevant: driver.veil_relevant,
      veil_run: driver.veil_run,
      veil_reason: driver.veil_reason.clone(),
      gate_passes: driver.gate_passes,
      ci_job_runs: driver.ci_job_runs,
    })
  }
}

const fn veil_source_name(source: VeilBaseSource) -> &'static str {
  match source {
    | VeilBaseSource::PullRequest => "PullRequest",
    | VeilBaseSource::MergeGroup => "MergeGroup",
    | VeilBaseSource::None => "None",
  }
}

const fn reason_name(reason: Reason) -> &'static str {
  match reason {
    | Reason::NoBase => "NoBase",
    | Reason::Changed => "Changed",
    | Reason::Unchanged => "Unchanged",
  }
}

fn ci_job_of(name: &str) -> Result<CiJob> {
  Ok(match name {
    | "Check" => CiJob::Check,
    | "Quint" => CiJob::Quint,
    | "Veil" => CiJob::Veil,
    | "Aislop" => CiJob::Aislop,
    | "Lean" => CiJob::Lean,
    | "QntMutants" => CiJob::QntMutants,
    | other => return Err(anyhow::anyhow!("driver parse failed: action=decideCiJob unknown CI job {other:?}")),
  })
}

fn gate_results(shape: &str, at: i64, bad: &str, picks: [String; 7]) -> Result<[String; 7]> {
  Ok(match shape {
    | "all" => core::array::from_fn(|_| "success".to_owned()),
    | "one" => {
      let at = usize::try_from(at)?;
      core::array::from_fn(|index| if index == at { bad.to_owned() } else { "success".to_owned() })
    },
    | "any" => picks,
    | other => return Err(anyhow::anyhow!("driver parse failed: action=decideGate unknown gate shape {other:?}")),
  })
}

impl GateVeilDriver {
  fn decide_veil(&mut self, event: &str, base: &str, base_is_commit: bool, changed: &[String]) -> Result {
    let source = VeilBaseSource::of(event.as_bytes());
    let chosen = if source == VeilBaseSource::None { "" } else { base };
    let listing: Vec<u8> = changed.iter().flat_map(|path| path.bytes().chain([0])).collect();
    self.veil_source = veil_source_name(source).to_owned();
    self.veil_relevant = veil_changes::any_relevant(&listing);
    let mut observations = Observations::NONE;
    for _ in 0..4 {
      match veil_changes::decide(chosen.as_bytes(), &observations) {
        | Step::Finish(reason) => {
          self.veil_run = reason.runs();
          self.veil_reason = reason_name(reason).to_owned();
          return Ok(());
        },
        | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(base_is_commit),
        | Step::Observe(Need::RelevantChange) => observations.relevant_change = Some(self.veil_relevant),
      }
    }
    Err(anyhow::anyhow!("veil decide did not finish for {event:?} {base:?}"))
  }
}

impl Driver for GateVeilDriver {
  type State = GateVeilState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self { veil_source: "None".to_owned(), veil_run: true, ..Self::default() },
      decideVeil(event: String, base: String, base_is_commit: bool, changed: Vec<String>) => {
        self.decide_veil(&event, &base, base_is_commit, &changed)?;
      },
      decideGate(
        event: String,
        gate_shape: String,
        gate_at: i64,
        gate_bad: String,
        ci: String,
        check: String,
        quint: String,
        veil: String,
        aislop: String,
        lean: String,
        qnt_mutants: String
      ) => {
        let results =
          gate_results(&gate_shape, gate_at, &gate_bad, [ci, check, quint, veil, aislop, lean, qnt_mutants])?;
        let [ci, check, quint, veil, aislop, lean, qnt_mutants] = results.each_ref().map(|result| result.as_bytes());
        self.gate_passes = all_succeeded(event.as_bytes(), ci, check, quint, veil, aislop, lean, qnt_mutants);
      },
      decideCiJob(workflow_is_ci: bool, event: String, job: String, lean_only: bool, dispatch_filter: String) => {
        let filter = DispatchJobFilter::parse(dispatch_filter.as_bytes());
        self.ci_job_runs = ci_check::should_run_ci_job(ci_job_of(&job)?, workflow_is_ci, event.as_bytes(), lean_only, filter);
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/workflow_gate_veil.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn workflow_gate_veil_matches_model() -> impl Driver {
  GateVeilDriver::default()
}

#[quint_run(spec = "../../models/tooling/workflow_gate_veil.qnt", max_samples = 200, max_steps = 16)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn workflow_gate_veil_matches_model_with_random_seed() -> impl Driver {
  GateVeilDriver::default()
}
