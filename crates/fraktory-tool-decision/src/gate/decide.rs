//! The decision of one gate.

use super::{Check, GateKind, Need, Observations, Reason, Run, Step, TargetRule};

/// The exit code with which `cargo-mutants` reports a missed mutant.
const MUTANTS_MISSED: u32 = 2;
/// The exit code with which `cargo-mutants` reports a mutant that timed out. It wins over [`MUTANTS_MISSED`].
const MUTANTS_TIMED_OUT: u32 = 3;
/// The exit code with which `cargo-mutants` reports that the tests failed before any mutation.
const MUTANTS_BASELINE_FAILED: u32 = 4;

/// Decides the next step of one gate from what has been observed so far.
///
/// The checks run in the order that `gate.sh` ran them, and the first one that does not pass finishes the decision.
/// Every gate but `rust` first looks at whether a changed file is one it checks.
#[must_use]
pub const fn decide(kind: GateKind, observations: &Observations) -> Step {
  // 引数を gate と呼ぶと、Aeneas が生成する Lean で名前空間 gate と衝突する。
  match kind {
    | GateKind::Red => decide_red(observations),
    | GateKind::Rust => decide_rust(observations),
    | GateKind::Quint => decide_quint(observations),
    | GateKind::QntMutants => decide_qnt_mutants(observations),
    | GateKind::Lean => decide_lean(observations),
    | GateKind::Mutants => decide_mutants(observations),
  }
}

const fn decide_red(observations: &Observations) -> Step {
  match observations.targets {
    | None => return Step::Observe(Need::Targets(TargetRule::RustOrQuint)),
    | Some(false) => return Step::Finish(Reason::NoTestChange),
    | Some(true) => {},
  }
  match observations.red_tests {
    | None => return Step::Observe(Need::Run(Check::RedTests)),
    | Some(Run::Passed) => return Step::Finish(Reason::PassedBeforeImplementation),
    | Some(Run::Failed) => {},
  }
  match observations.failure_points_at_change {
    | None => Step::Observe(Need::FailurePointsAtChange),
    | Some(false) => Step::Finish(Reason::FailureUnrelatedToChange),
    | Some(true) => Step::Finish(Reason::Red),
  }
}

const fn decide_rust(observations: &Observations) -> Step {
  match observations.fmt {
    | None => return Step::Observe(Need::Run(Check::Fmt)),
    | Some(Run::Failed) => return Step::Finish(Reason::FormattingDiffers),
    | Some(Run::Passed) => {},
  }
  match observations.clippy {
    | None => return Step::Observe(Need::Run(Check::Clippy)),
    | Some(Run::Failed) => return Step::Finish(Reason::ClippyWarned),
    | Some(Run::Passed) => {},
  }
  match observations.tests {
    | None => Step::Observe(Need::Run(Check::Tests)),
    | Some(Run::Failed) => Step::Finish(Reason::TestsFailed),
    | Some(Run::Passed) => Step::Finish(Reason::RustPassed),
  }
}

const fn decide_quint(observations: &Observations) -> Step {
  match observations.targets {
    | None => return Step::Observe(Need::Targets(TargetRule::RustOrQuint)),
    | Some(false) => return Step::Finish(Reason::NoRustOrQuintChange),
    | Some(true) => {},
  }
  match observations.verify_model {
    | None => return Step::Observe(Need::Run(Check::VerifyModel)),
    | Some(Run::Failed) => return Step::Finish(Reason::ModelCheckFailed),
    | Some(Run::Passed) => {},
  }
  match observations.test_model {
    | None => Step::Observe(Need::Run(Check::TestModel)),
    | Some(Run::Failed) => Step::Finish(Reason::ModelConformanceFailed),
    | Some(Run::Passed) => Step::Finish(Reason::QuintPassed),
  }
}

const fn decide_qnt_mutants(observations: &Observations) -> Step {
  match observations.targets {
    | None => return Step::Observe(Need::Targets(TargetRule::Qnt)),
    | Some(false) => return Step::Finish(Reason::NoQntChange),
    | Some(true) => {},
  }
  match observations.mutate_model_task {
    | None => return Step::Observe(Need::MutateModelTask),
    | Some(false) => return Step::Finish(Reason::MutateModelTaskMissing),
    | Some(true) => {},
  }
  match observations.mutate_model {
    | None => Step::Observe(Need::Run(Check::MutateModel)),
    | Some(Run::Failed) => Step::Finish(Reason::QntMutantSurvived),
    | Some(Run::Passed) => Step::Finish(Reason::QntMutantsRejected),
  }
}

const fn decide_lean(observations: &Observations) -> Step {
  match observations.targets {
    | None => return Step::Observe(Need::Targets(TargetRule::VerifiedByLean)),
    | Some(false) => return Step::Finish(Reason::NoLeanChange),
    | Some(true) => {},
  }
  match observations.verify_lean {
    | None => Step::Observe(Need::Run(Check::VerifyLean)),
    | Some(Run::Failed) => Step::Finish(Reason::LeanFailed),
    | Some(Run::Passed) => Step::Finish(Reason::LeanPassed),
  }
}

const fn decide_mutants(observations: &Observations) -> Step {
  match observations.targets {
    | None => return Step::Observe(Need::Targets(TargetRule::ProductionRust)),
    | Some(false) => return Step::Finish(Reason::NoProductionChange),
    | Some(true) => {},
  }
  let status = match observations.mutants {
    | None => return Step::Observe(Need::Mutants),
    | Some(status) => status,
  };
  if status == MUTANTS_TIMED_OUT {
    // cargo-mutants は時間切れ（3）を見逃し（2）より優先して返すので、3 でも missed.txt を見る。
    match observations.missed_mutants {
      | None => return Step::Observe(Need::MissedMutants),
      | Some(true) => return Step::Finish(Reason::MutantsMissed),
      | Some(false) => return Step::Finish(Reason::MutantsTimedOut),
    }
  }
  // 整数の値で match すると、Lean の証明で `0#32#uscalar` の形の値が残って扱いにくいので、if で比べる。
  if status == 0 {
    Step::Finish(Reason::AllMutantsCaught)
  } else if status == MUTANTS_MISSED {
    Step::Finish(Reason::MutantsMissed)
  } else if status == MUTANTS_BASELINE_FAILED {
    Step::Finish(Reason::BaselineFailed)
  } else {
    Step::Finish(Reason::MutantsExited(status))
  }
}
