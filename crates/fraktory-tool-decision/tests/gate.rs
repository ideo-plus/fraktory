//! Examples and properties of the decisions of `gate.sh`.
//!
//! The properties are the invariants of `models/tooling/gate.qnt`, and `verification/lean/FraktoryVerification/
//! Tooling/Gate.lean` proves them on the translated functions.

use fraktory_tool_decision::gate::{
  decide, failure_points_at_change, BaseChoice, GateKind, Need, Observations, Outcome, Reason, Run, StderrPlan, Step,
  TargetRule, TranslateDir, CANDIDATE_KINDS, HEADER_LIMIT, LINE_BYTES, STDERR_LIMIT, TAIL_LINES,
};
use proptest::prelude::*;

const GATES: [GateKind; 6] =
  [GateKind::Red, GateKind::Rust, GateKind::Quint, GateKind::QntMutants, GateKind::Lean, GateKind::Mutants];

const VERIFY_LEAN: &[u8] = b"translate() {\n  local crate_dir=$repo_root/$1\n}\n  translate crates/fraktory-domain fraktory_domain \"${domain_start_from[@]}\"\n  translate crates/fraktory-tool-decision fraktory_tool_decision \"${tool_decision_start_from[@]}\"\n";

fn finish(gate: GateKind, observations: &Observations) -> Reason {
  match decide(gate, observations) {
    | Step::Finish(reason) => reason,
    | Step::Observe(need) => panic!("{gate:?} still needs {need:?}"),
  }
}

fn targets(rule: TargetRule, changed: &str) -> bool {
  rule.any(changed.as_bytes(), VERIFY_LEAN)
}

#[test]
fn rust_or_quint_targets_files_ending_in_rs_or_qnt() {
  assert!(targets(TargetRule::RustOrQuint, "docs/a.md\ncrates/x/tests/a.rs\n"));
  assert!(targets(TargetRule::RustOrQuint, "models/a.qnt"));
  assert!(targets(TargetRule::RustOrQuint, ".rs\n"));
  assert!(!targets(TargetRule::RustOrQuint, "a.rsx\nscripts/qnt\na.rs.md\n"));
  assert!(!targets(TargetRule::RustOrQuint, ""));
}

#[test]
fn qnt_targets_only_qnt_files() {
  assert!(targets(TargetRule::Qnt, "a.rs\nmodels/tooling/gate.qnt\n"));
  assert!(!targets(TargetRule::Qnt, "a.rs\nmodels/tooling/gate.qnt.md\n"));
}

#[test]
fn verified_by_lean_targets_translated_crates_and_proofs() {
  assert!(targets(TargetRule::VerifiedByLean, "crates/fraktory-domain/src/lib.rs\n"));
  assert!(targets(TargetRule::VerifiedByLean, "crates/fraktory-tool-decision/Cargo.toml\n"));
  assert!(targets(TargetRule::VerifiedByLean, "verification/lean/FraktoryVerification.lean\n"));
  assert!(!targets(TargetRule::VerifiedByLean, "crates/fraktory-domainx/src/lib.rs\n"));
  assert!(!targets(TargetRule::VerifiedByLean, "verification/lean\nverification/leanx/a\n"));
  assert!(!targets(TargetRule::VerifiedByLean, "tools/req-trace/src/main.rs\nxtask/src/main.rs\n"));
}

#[test]
fn verified_by_lean_looks_only_inside_the_given_range() {
  let rule = TargetRule::VerifiedByLean;
  assert!(!rule.matches(b"verification/lean/file.rs", 0, 12, VERIFY_LEAN));
  assert!(!rule.matches(b"crates/fraktory-domain/src/lib.rs", 0, 22, VERIFY_LEAN));
  assert!(rule.matches(b"crates/fraktory-domain/src/lib.rs", 0, 23, VERIFY_LEAN));
  assert!(rule.matches(b"verification/lean/file.rs", 0, 18, VERIFY_LEAN));
}

#[test]
fn production_rust_targets_sources_of_crates() {
  assert!(targets(TargetRule::ProductionRust, "crates/fraktory-domain/src/attractor/node_id.rs\n"));
  assert!(targets(TargetRule::ProductionRust, "crates/x/src/.rs\n"));
  assert!(!targets(TargetRule::ProductionRust, "crates/fraktory-domain/tests/node_id.rs\n"));
  assert!(!targets(TargetRule::ProductionRust, "crates/src/lib.rs\ncrates//src/a.rs\ncrates/x/src.rs\n"));
  assert!(!targets(TargetRule::ProductionRust, "xtask/src/main.rs\ncrates/x/src/a.rsx\n"));
}

#[test]
fn translate_dirs_follow_the_sed_expression() {
  let dir = TranslateDir::find(VERIFY_LEAN, 0).unwrap();
  assert_eq!(&VERIFY_LEAN[dir.start..dir.end], b"crates/fraktory-domain");
  let second = TranslateDir::find(VERIFY_LEAN, dir.next).unwrap();
  assert_eq!(&VERIFY_LEAN[second.start..second.end], b"crates/fraktory-tool-decision");
  assert_eq!(TranslateDir::find(VERIFY_LEAN, second.next), None);
  assert!(TranslateDir::readable(VERIFY_LEAN));
  assert!(!TranslateDir::readable(b""));
  assert!(!TranslateDir::readable(b"  translate crates/a\n   translate crates/b x\ntranslate crates/c x\n"));
  assert!(!TranslateDir::readable(b"  translate  crates/a x\n"));
  assert!(TranslateDir::readable(b"  translate  crates/a x\n  translate  crates/b x\n"));
}

#[test]
fn red_succeeds_only_when_a_changed_test_fails() {
  let mut observations = Observations::NONE;
  assert_eq!(decide(GateKind::Red, &observations), Step::Observe(Need::Targets(TargetRule::RustOrQuint)));
  observations.targets = Some(false);
  assert_eq!(finish(GateKind::Red, &observations), Reason::NoTestChange);
  observations.targets = Some(true);
  observations.red_tests = Some(Run::Passed);
  assert_eq!(finish(GateKind::Red, &observations), Reason::PassedBeforeImplementation);
  observations.red_tests = Some(Run::Failed);
  assert_eq!(decide(GateKind::Red, &observations), Step::Observe(Need::FailurePointsAtChange));
  observations.failure_points_at_change = Some(false);
  assert_eq!(finish(GateKind::Red, &observations), Reason::FailureUnrelatedToChange);
  observations.failure_points_at_change = Some(true);
  assert_eq!(finish(GateKind::Red, &observations).outcome(), Outcome::Success);
}

#[test]
fn mutants_reads_missed_mutants_only_after_a_timeout() {
  let mut observations = Observations { targets: Some(true), ..Observations::NONE };
  for (status, reason) in [
    (0, Reason::AllMutantsCaught),
    (2, Reason::MutantsMissed),
    (4, Reason::BaselineFailed),
    (1, Reason::MutantsExited(1)),
  ] {
    observations.mutants = Some(status);
    assert_eq!(finish(GateKind::Mutants, &observations), reason);
  }
  observations.mutants = Some(3);
  assert_eq!(decide(GateKind::Mutants, &observations), Step::Observe(Need::MissedMutants));
  observations.missed_mutants = Some(true);
  assert_eq!(finish(GateKind::Mutants, &observations), Reason::MutantsMissed);
  observations.missed_mutants = Some(false);
  assert_eq!(finish(GateKind::Mutants, &observations).outcome(), Outcome::PartialSuccess);
}

#[test]
fn failure_points_follow_compile_errors_and_panics() {
  let log = b"warning: unused\n  --> crates/x/src/w.rs:1:1\nerror[E0425]: cannot find\n  --> crates/x/tests/e.rs:3:5\n\
thread 'a' panicked at crates/x/tests/p.rs:9:1:\nmodels/attractor/value_rules.qnt failed\n";
  assert!(failure_points_at_change(log, b"crates/x/tests/e.rs\n"));
  assert!(failure_points_at_change(log, b"docs/a.md\ncrates/x/tests/p.rs\n"));
  assert!(failure_points_at_change(log, b"models/other/value_rules.qnt\n"));
  assert!(!failure_points_at_change(log, b"crates/x/src/w.rs\n"));
  assert!(!failure_points_at_change(log, b"crates/x/tests/e\ncrates/x/tests/e.r\n"));
  assert!(!failure_points_at_change(b"error: x\nwarning: y\n  --> crates/a.rs:1:1\n", b"crates/a.rs\n"));
}

#[test]
fn base_choice_takes_the_first_kind_with_a_ref() {
  assert_eq!(BaseChoice::of([0, 1, 1, 0]), BaseChoice::Use(1));
  assert_eq!(BaseChoice::of([0, 0, 0, 2]), BaseChoice::Ambiguous(3));
  assert_eq!(BaseChoice::of([2, 1, 0, 0]), BaseChoice::Ambiguous(0));
  assert_eq!(BaseChoice::of([0; CANDIDATE_KINDS]), BaseChoice::NotFound);
}

#[test]
fn stderr_shows_the_last_forty_lines_cut_to_three_hundred_bytes() {
  let mut log = Vec::new();
  for line in 0..50 {
    log.extend(format!("{line:03}").bytes());
    log.extend(std::iter::repeat_n(b'x', if line == 49 { 400 } else { 0 }));
    log.push(b'\n');
  }
  let plan = StderrPlan::new(10, &log);
  assert_eq!(plan.lines().len(), TAIL_LINES);
  assert_eq!(&log[plan.lines()[0].range()], b"010");
  assert_eq!(plan.lines()[TAIL_LINES - 1].range().len(), LINE_BYTES);
  assert_eq!(StderrPlan::new(5, b"").lines().len(), 0);
  assert_eq!(StderrPlan::new(5, b"\n").lines().len(), 1);
  assert_eq!(StderrPlan::new(HEADER_LIMIT + 7, b"").header_len(), HEADER_LIMIT);
}

fn arbitrary_run() -> impl Strategy<Value = Option<Run>> {
  prop_oneof![Just(None), Just(Some(Run::Passed)), Just(Some(Run::Failed))]
}

prop_compose! {
  fn arbitrary_observations()(
    targets in any::<Option<bool>>(),
    red_tests in arbitrary_run(),
    failure_points_at_change in any::<Option<bool>>(),
    fmt in arbitrary_run(),
    clippy in arbitrary_run(),
    tests in arbitrary_run(),
    verify_model in arbitrary_run(),
    test_model in arbitrary_run(),
    mutate_model_task in any::<Option<bool>>(),
    mutate_model in arbitrary_run(),
    verify_lean in arbitrary_run(),
    mutants in prop_oneof![Just(None), (0u32..6).prop_map(Some), any::<u32>().prop_map(Some)],
    missed_mutants in any::<Option<bool>>(),
  ) -> Observations {
    Observations {
      targets, red_tests, failure_points_at_change, fmt, clippy, tests, verify_model, test_model, mutate_model_task,
      mutate_model, verify_lean, mutants, missed_mutants,
    }
  }
}

fn arbitrary_gate() -> impl Strategy<Value = GateKind> {
  proptest::sample::select(GATES.to_vec())
}

/// `checkFailed` of `models/tooling/gate.qnt`: the gate's own checks that ran and did not pass. For red, the tests
/// passing before the implementation and a failure away from the change are failures of the gate.
fn check_failed(gate: GateKind, o: &Observations) -> bool {
  let failed = |run: Option<Run>| run == Some(Run::Failed);
  let targeted = o.targets == Some(true);
  match gate {
    | GateKind::Red => targeted && (o.red_tests == Some(Run::Passed) || o.failure_points_at_change == Some(false)),
    | GateKind::Rust => failed(o.fmt) || failed(o.clippy) || failed(o.tests),
    | GateKind::Quint => targeted && (failed(o.verify_model) || failed(o.test_model)),
    | GateKind::QntMutants => targeted && (o.mutate_model_task == Some(false) || failed(o.mutate_model)),
    | GateKind::Lean => targeted && failed(o.verify_lean),
    | GateKind::Mutants => {
      targeted
        && match o.mutants {
          | Some(3) => o.missed_mutants == Some(true),
          | Some(status) => status != 0,
          | None => false,
        }
    },
  }
}

/// `everyCheckPassed` of `models/tooling/gate.qnt`.
fn every_check_passed(gate: GateKind, o: &Observations) -> bool {
  let passed = |run: Option<Run>| run == Some(Run::Passed);
  let targeted = o.targets == Some(true);
  match gate {
    | GateKind::Red => targeted && o.red_tests == Some(Run::Failed) && o.failure_points_at_change == Some(true),
    | GateKind::Rust => passed(o.fmt) && passed(o.clippy) && passed(o.tests),
    | GateKind::Quint => targeted && passed(o.verify_model) && passed(o.test_model),
    | GateKind::QntMutants => targeted && o.mutate_model_task == Some(true) && passed(o.mutate_model),
    | GateKind::Lean => targeted && passed(o.verify_lean),
    | GateKind::Mutants => targeted && o.mutants == Some(0),
  }
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(2000))]

  // gate.qnt の noTargetIsSkipped。Lean の noTargetIsSkipped。
  #[test]
  fn no_target_is_skipped(gate in arbitrary_gate(), observations in arbitrary_observations()) {
    prop_assume!(gate != GateKind::Rust);
    let observations = Observations { targets: Some(false), ..observations };
    let outcome = finish(gate, &observations).outcome();
    let expected = if gate == GateKind::Red { Outcome::Retry } else { Outcome::Skipped };
    prop_assert_eq!(outcome, expected);
  }

  // gate.qnt の failedCheckNeverSucceeds。Lean の failedCheckNeverSucceeds。
  #[test]
  fn a_failed_check_never_succeeds(gate in arbitrary_gate(), observations in arbitrary_observations()) {
    if let Step::Finish(reason) = decide(gate, &observations) {
      if check_failed(gate, &observations) {
        prop_assert!(!matches!(reason.outcome(), Outcome::Success | Outcome::PartialSuccess));
      }
    }
  }

  // gate.qnt の successNeedsEveryCheck。Lean の successNeedsEveryCheck。
  #[test]
  fn success_needs_every_check(gate in arbitrary_gate(), observations in arbitrary_observations()) {
    if let Step::Finish(reason) = decide(gate, &observations) {
      if reason.outcome() == Outcome::Success {
        prop_assert!(every_check_passed(gate, &observations));
      }
    }
  }

  // decide は、まだ観測していないものだけを求める。xtask のループが止まる理由。
  #[test]
  fn decide_needs_only_what_is_unobserved(gate in arbitrary_gate(), observations in arbitrary_observations()) {
    if let Step::Observe(need) = decide(gate, &observations) {
      let unobserved = match need {
        | Need::Targets(rule) => observations.targets.is_none() && gate.target_rule() == Some(rule),
        | Need::Run(check) => {
          use fraktory_tool_decision::gate::Check;
          match check {
            | Check::RedTests => observations.red_tests.is_none(),
            | Check::Fmt => observations.fmt.is_none(),
            | Check::Clippy => observations.clippy.is_none(),
            | Check::Tests => observations.tests.is_none(),
            | Check::VerifyModel => observations.verify_model.is_none(),
            | Check::TestModel => observations.test_model.is_none(),
            | Check::MutateModel => observations.mutate_model.is_none(),
            | Check::VerifyLean => observations.verify_lean.is_none(),
          }
        },
        | Need::FailurePointsAtChange => observations.failure_points_at_change.is_none(),
        | Need::MutateModelTask => observations.mutate_model_task.is_none(),
        | Need::Mutants => observations.mutants.is_none(),
        | Need::MissedMutants => observations.missed_mutants.is_none(),
      };
      prop_assert!(unobserved);
    }
  }

  // どの入力でも panic しない。Lean の各 spec が同じことを示す。
  #[test]
  fn byte_decisions_never_panic(
    changed in proptest::collection::vec(any::<u8>(), 0..300),
    script in proptest::collection::vec(any::<u8>(), 0..300),
    counts in proptest::array::uniform4(0usize..3),
  ) {
    for rule in [TargetRule::RustOrQuint, TargetRule::Qnt, TargetRule::VerifiedByLean, TargetRule::ProductionRust] {
      let _ = rule.any(&changed, &script);
    }
    let _ = TranslateDir::readable(&script);
    let _ = failure_points_at_change(&script, &changed);
    let _ = BaseChoice::of(counts);
  }
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(300))]

  // gate.qnt の stderrWithinLimit。Lean の stderrWithinLimit。
  #[test]
  fn stderr_stays_within_the_limit(
    header_len in prop_oneof![0usize..20_000, (HEADER_LIMIT - 10)..=(STDERR_LIMIT + 10), any::<usize>()],
    log in prop_oneof![
      proptest::collection::vec(prop_oneof![Just(b'\n'), any::<u8>()], 0..12_000),
      // 長い行ばかりのログ。切る前の行が 300 バイトを超え、末尾の 40 行で上限に近づく。
      proptest::collection::vec(proptest::collection::vec(any::<u8>().prop_filter("one line", |b| *b != b'\n'), 250..400), 0..60)
        .prop_map(|lines| lines.join(&b'\n')),
    ],
  ) {
    let plan = StderrPlan::new(header_len, &log);
    prop_assert!(plan.written() <= STDERR_LIMIT);
    prop_assert!(3 * plan.written() + "PARTIAL_SUCCESS".len() <= 65_536);
    prop_assert!(plan.lines().len() <= TAIL_LINES);
    for line in plan.lines() {
      prop_assert!(line.range().len() <= LINE_BYTES);
      prop_assert!(line.range().end <= log.len());
    }
  }
}
