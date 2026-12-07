//! Checks the rules of the reference model `models/tooling/gate.qnt` against the decisions of `gate.sh`.
//!
//! - The targets of a gate from the changed files: `GateKind::target_rule`, `TargetRule::any`
//! - The crates that `verify-lean.sh` translates: `TranslateDir::readable`, `TargetRule::VerifiedByLean`
//! - The outcome from the check results: `decide`, `Reason::outcome`
//! - What the gate writes to standard error: `StderrPlan::new`, `StderrPlan::written`

use fraktory_tool_decision::gate::{
  decide, Check, GateKind, Need, Observations, Outcome, Reason, Run, StderrPlan, Step, TranslateDir,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

/// The model state that the driver reproduces. The field order is the order in which mutate-model picks "the first
/// field that differs". The model also holds the inputs of the last gate (`last_gate`, `last_observed`) for its
/// invariants; they are not compared.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct GateState {
  gate_name: String,
  has_target: bool,
  outcome: String,
  reason: String,
  stderr_bytes: i64,
}

/// The check results that the model picked for one gate. `true` means that the check exited with 0.
#[derive(Clone, Copy)]
struct Picked {
  red_tests: bool,
  failure_points_at_change: bool,
  fmt: bool,
  clippy: bool,
  tests: bool,
  verify_model: bool,
  test_model: bool,
  mutate_model_task: bool,
  mutate_model: bool,
  verify_lean: bool,
  mutants_status: u32,
  missed_mutants: bool,
}

#[derive(Default)]
struct GateDriver {
  gate_name: String,
  has_target: bool,
  outcome: String,
  reason: String,
  stderr_bytes: i64,
}

impl State<GateDriver> for GateState {
  fn from_driver(driver: &GateDriver) -> Result<Self> {
    Ok(Self {
      gate_name: driver.gate_name.clone(),
      has_target: driver.has_target,
      outcome: driver.outcome.clone(),
      reason: driver.reason.clone(),
      stderr_bytes: driver.stderr_bytes,
    })
  }
}

// mutate-model の照合器は、エラーの文の目印 `driver parse failed: action=<action>` で、driver の変換の失敗（項目 parse）と
// action を見分ける。
fn parse_gate(name: &str) -> Result<GateKind> {
  Ok(match name {
    | "red" => GateKind::Red,
    | "rust" => GateKind::Rust,
    | "quint" => GateKind::Quint,
    | "qnt-mutants" => GateKind::QntMutants,
    | "lean" => GateKind::Lean,
    | "mutants" => GateKind::Mutants,
    | other => return Err(anyhow::anyhow!("driver parse failed: action=runGate unknown gate {other:?}")),
  })
}

const fn run_of(passed: bool) -> Run {
  if passed {
    Run::Passed
  } else {
    Run::Failed
  }
}

const fn passed(check: Check, picked: Picked) -> bool {
  match check {
    | Check::RedTests => picked.red_tests,
    | Check::Fmt => picked.fmt,
    | Check::Clippy => picked.clippy,
    | Check::Tests => picked.tests,
    | Check::VerifyModel => picked.verify_model,
    | Check::TestModel => picked.test_model,
    | Check::MutateModel => picked.mutate_model,
    | Check::VerifyLean => picked.verify_lean,
  }
}

const fn outcome_word(outcome: Outcome) -> &'static str {
  match outcome {
    | Outcome::Success => "SUCCESS",
    | Outcome::PartialSuccess => "PARTIAL_SUCCESS",
    | Outcome::Retry => "RETRY",
    | Outcome::Fail => "FAIL",
    | Outcome::Skipped => "SKIPPED",
  }
}

const fn reason_name(reason: Reason) -> &'static str {
  match reason {
    | Reason::NoTestChange => "NoTestChange",
    | Reason::PassedBeforeImplementation => "PassedBeforeImplementation",
    | Reason::FailureUnrelatedToChange => "FailureUnrelatedToChange",
    | Reason::Red => "Red",
    | Reason::FormattingDiffers => "FormattingDiffers",
    | Reason::ClippyWarned => "ClippyWarned",
    | Reason::TestsFailed => "TestsFailed",
    | Reason::RustPassed => "RustPassed",
    | Reason::NoRustOrQuintChange => "NoRustOrQuintChange",
    | Reason::ModelCheckFailed => "ModelCheckFailed",
    | Reason::ModelConformanceFailed => "ModelConformanceFailed",
    | Reason::QuintPassed => "QuintPassed",
    | Reason::NoQntChange => "NoQntChange",
    | Reason::MutateModelTaskMissing => "MutateModelTaskMissing",
    | Reason::QntMutantSurvived => "QntMutantSurvived",
    | Reason::QntMutantsRejected => "QntMutantsRejected",
    | Reason::NoLeanChange => "NoLeanChange",
    | Reason::LeanFailed => "LeanFailed",
    | Reason::LeanPassed => "LeanPassed",
    | Reason::NoProductionChange => "NoProductionChange",
    | Reason::AllMutantsCaught => "AllMutantsCaught",
    | Reason::MutantsTimedOut => "MutantsTimedOut",
    | Reason::MutantsMissed => "MutantsMissed",
    | Reason::BaselineFailed => "BaselineFailed",
    | Reason::MutantsExited(_) => "MutantsExited",
  }
}

/// The lines joined as a command prints them: each followed by a newline.
fn lines(items: &[String]) -> Vec<u8> {
  items.iter().flat_map(|item| item.bytes().chain(*b"\n")).collect()
}

/// Runs [`decide`] to its end, answering each need from the picked results, as the xtask answers it from the commands.
fn finish(gate: GateKind, changed: &[u8], script: &[u8], picked: Picked) -> Result<Reason> {
  let mut observations = Observations::NONE;
  // 観測の項目は13個なので、それより多く求められたら判断が止まっていない。
  for _ in 0..16 {
    match decide(gate, &observations) {
      | Step::Finish(reason) => return Ok(reason),
      | Step::Observe(need) => match need {
        | Need::Targets(rule) => observations.targets = Some(rule.any(changed, script)),
        | Need::Run(check) => {
          let run = Some(run_of(passed(check, picked)));
          match check {
            | Check::RedTests => observations.red_tests = run,
            | Check::Fmt => observations.fmt = run,
            | Check::Clippy => observations.clippy = run,
            | Check::Tests => observations.tests = run,
            | Check::VerifyModel => observations.verify_model = run,
            | Check::TestModel => observations.test_model = run,
            | Check::MutateModel => observations.mutate_model = run,
            | Check::VerifyLean => observations.verify_lean = run,
          }
        },
        | Need::FailurePointsAtChange => observations.failure_points_at_change = Some(picked.failure_points_at_change),
        | Need::MutateModelTask => observations.mutate_model_task = Some(picked.mutate_model_task),
        | Need::Mutants => observations.mutants = Some(picked.mutants_status),
        | Need::MissedMutants => observations.missed_mutants = Some(picked.missed_mutants),
      },
    }
  }
  Err(anyhow::anyhow!("decide did not finish for {gate:?}"))
}

/// A log of `line_count` lines of `line_len` bytes. The last newline is dropped when `trailing_newline` is false and
/// the lines are not empty (an empty last line needs its newline to exist).
fn log_of(line_count: usize, line_len: usize, trailing_newline: bool) -> Vec<u8> {
  let mut log = Vec::with_capacity(line_count * (line_len + 1));
  for _ in 0..line_count {
    log.extend(std::iter::repeat_n(b'x', line_len));
    log.push(b'\n');
  }
  if !trailing_newline && line_len > 0 {
    log.pop();
  }
  log
}

impl GateDriver {
  fn run_gate(&mut self, gate_text: &str, changed: &[String], script: &[String], picked: Picked) -> Result {
    let gate = parse_gate(gate_text)?;
    let changed = lines(changed);
    let script = lines(script);
    self.gate_name = gate_text.to_owned();
    self.has_target = gate.target_rule().is_some_and(|rule| rule.any(&changed, &script));
    if gate == GateKind::Lean && !TranslateDir::readable(&script) {
      self.outcome = String::new();
      self.reason = "LeanCratesUnreadable".to_owned();
      return Ok(());
    }
    let reason = finish(gate, &changed, &script, picked)?;
    self.outcome = outcome_word(reason.outcome()).to_owned();
    self.reason = reason_name(reason).to_owned();
    Ok(())
  }

  fn plan_stderr(&mut self, header_len: i64, line_count: i64, line_len: i64, trailing_newline: bool) -> Result {
    let log = log_of(usize::try_from(line_count)?, usize::try_from(line_len)?, trailing_newline);
    let plan = StderrPlan::new(usize::try_from(header_len)?, &log);
    self.stderr_bytes = i64::try_from(plan.written())?;
    Ok(())
  }
}

impl Driver for GateDriver {
  type State = GateState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self::default(),
      runGate(
        gate_text: String,
        changed: Vec<String>,
        script: Vec<String>,
        red_tests: bool,
        failure_points_at_change: bool,
        fmt: bool,
        clippy: bool,
        tests: bool,
        verify_model: bool,
        test_model: bool,
        mutate_model_task: bool,
        mutate_model: bool,
        verify_lean: bool,
        mutants_status: i64,
        missed_mutants: bool
      ) => {
        let picked = Picked {
          red_tests,
          failure_points_at_change,
          fmt,
          clippy,
          tests,
          verify_model,
          test_model,
          mutate_model_task,
          mutate_model,
          verify_lean,
          mutants_status: u32::try_from(mutants_status)?,
          missed_mutants,
        };
        self.run_gate(&gate_text, &changed, &script, picked)?;
      },
      planStderr(header_len: i64, line_count: i64, line_len: i64, trailing_newline: bool) => {
        self.plan_stderr(header_len, line_count, line_len, trailing_newline)?;
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/gate.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn gate_matches_model() -> impl Driver {
  GateDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/gate.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn gate_matches_model_with_random_seed() -> impl Driver {
  GateDriver::default()
}
