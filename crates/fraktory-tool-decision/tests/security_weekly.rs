//! Examples and properties of the decisions of `security.yml` and `verification-weekly.yml`.
//!
//! The properties are the invariants of `models/tooling/security_weekly.qnt`, and `verification/lean/
//! FraktoryVerification/Tooling/SecurityWeekly.lean` proves them on the translated functions. Each property compares
//! the decision with a reference written with the standard library.

use fraktory_tool_decision::workflow::{
  trivy::{self, Finding, Section, Verdict},
  weekly::{self, Durations, Reason, Step},
};
use proptest::prelude::*;

const fn verdict_name(verdict: Verdict) -> &'static str {
  match verdict {
    | Verdict::MissingReport => "MissingReport",
    | Verdict::Clean => "Clean",
    | Verdict::Found => "Found",
  }
}

fn step_name(step: Step) -> &'static str {
  match step {
    | Step::Finish(Reason::NotScheduled) => "NotScheduled",
    | Step::Finish(Reason::Unchanged) => "Unchanged",
    | Step::Finish(Reason::Moved) => "Moved",
    | Step::ObservePrevious => "ObservePrevious",
  }
}

fn counted_reference(section: u8, status: &[u8]) -> bool {
  section != 1 || status == b"FAIL"
}

fn section_of(section: u8) -> Section {
  match section {
    | 0 => Section::Vulnerability,
    | 1 => Section::Misconfiguration,
    | _ => Section::Secret,
  }
}

/// The last match of `<prefix>[0-9]+<suffix>` in `log`, found by trying every start, with the longest run of digits.
fn last_number_reference(log: &[u8], prefix: &[u8], suffix: &[u8]) -> Option<(usize, usize)> {
  (0..log.len()).rev().find_map(|at| {
    let start = at + prefix.len();
    if !log[at..].starts_with(prefix) {
      return None;
    }
    let end = start + log[start..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    (end > start && log[end..].starts_with(suffix)).then_some((start, end))
  })
}

#[test]
fn a_misconfiguration_counts_only_when_its_status_is_fail() {
  assert!(Finding::new(Section::Misconfiguration, b"FAIL", 1).counted());
  for status in [&b"PASS"[..], b"fail", b"", b"FAIL ", b"EXCEPTION"] {
    assert!(!Finding::new(Section::Misconfiguration, status, 1).counted(), "{status:?}");
  }
  for status in [&b"PASS"[..], b""] {
    assert!(Finding::new(Section::Vulnerability, status, 1).counted());
    assert!(Finding::new(Section::Secret, status, 1).counted());
  }
}

#[test]
fn the_verdict_follows_the_report_and_the_counted_findings() {
  let pass = Finding::new(Section::Misconfiguration, b"PASS", 1);
  let fail = Finding::new(Section::Misconfiguration, b"FAIL", 2);
  let secret = Finding::new(Section::Secret, b"", 2);
  assert_eq!(verdict_name(trivy::decide(false, &[fail])), "MissingReport");
  assert_eq!(verdict_name(trivy::decide(true, &[])), "Clean");
  assert_eq!(verdict_name(trivy::decide(true, &[pass])), "Clean");
  assert_eq!(verdict_name(trivy::decide(true, &[pass, fail])), "Found");
  assert_eq!(trivy::occurrences(&[pass, fail, secret, pass], 2), 2);
  assert_eq!(trivy::occurrences(&[pass, fail, secret, pass], 1), 0);
  assert!(trivy::decide(true, &[pass]).passes());
  assert!(!trivy::decide(true, &[secret]).passes());
  assert!(!trivy::decide(false, &[]).passes());
}

#[test]
fn only_a_scheduled_run_reads_the_previous_run() {
  assert_eq!(step_name(weekly::decide(b"workflow_dispatch", b"abc", None)), "NotScheduled");
  assert_eq!(step_name(weekly::decide(b"schedule", b"abc", None)), "ObservePrevious");
  assert_eq!(step_name(weekly::decide(b"schedule", b"abc", Some(b"abc"))), "Unchanged");
  assert_eq!(step_name(weekly::decide(b"schedule", b"abc", Some(b""))), "Moved");
  assert_eq!(step_name(weekly::decide(b"schedule", b"abc", Some(b"abd"))), "Moved");
  assert_eq!(step_name(weekly::decide(b"Schedule", b"abc", None)), "NotScheduled");
  assert!(Reason::NotScheduled.runs() && Reason::Moved.runs() && !Reason::Unchanged.runs());
}

#[test]
fn the_veil_log_gives_the_last_numbers() {
  let log = b"Selected lake: /x (Lake 5)\n[Veil] Running Veil's model checker\n[Veil] Explored 12 states.\n\
    {\"elapsedMs\":3}\n[Veil] Explored 3360 states.\n{\"x\":1,\"elapsedMs\":55}\n[ok] No violation found (114986ms).\n";
  let text = |range: Option<(usize, usize)>| range.map(|(start, end)| &log[start..end]);
  assert_eq!(text(weekly::explored_states(log)), Some(&b"3360"[..]));
  assert_eq!(text(weekly::explore_ms(log)), Some(&b"55"[..]));
  assert_eq!(text(weekly::checker_ms(log)), Some(&b"114986"[..]));
  let none = b"[ok] No violation found (ms)\n[Veil] Explored 5 states\n{\"elapsedMs\": 9}\n";
  assert!(weekly::checker_ms(none).is_none());
  assert!(weekly::explored_states(none).is_none());
  assert!(weekly::explore_ms(none).is_none());
  assert!(weekly::starts_checker(b"x [Veil] Running Veil's model checker (compiled)"));
  assert!(!weekly::starts_checker(b"[Veil] Running Veil's model"));
}

#[test]
fn the_time_splits_at_the_start_of_the_checker() {
  let split = Durations::of(1000, Some(1579), 1694);
  assert_eq!((split.total, split.build, split.check), (Some(694), Some(579), Some(115)));
  let unknown = Durations::of(1000, None, 1694);
  assert_eq!((unknown.total, unknown.build, unknown.check), (Some(694), None, None));
  let back = Durations::of(1000, None, 990);
  assert_eq!(back.total, Some(-10));
  assert_eq!(Durations::of(i64::MIN, None, 1).total, None);
}

#[test]
fn the_issue_names_failed_and_cancelled_jobs() {
  assert!(weekly::failed(b"failure"));
  assert!(weekly::failed(b"cancelled"));
  for result in [&b"success"[..], b"skipped", b"", b"Failure", b"failure "] {
    assert!(!weekly::failed(result), "{result:?}");
  }
}

fn status() -> impl Strategy<Value = Vec<u8>> {
  prop_oneof![
    3 => Just(b"FAIL".to_vec()),
    1 => Just(b"PASS".to_vec()),
    1 => Just(b"fail".to_vec()),
    1 => Just(Vec::new()),
    1 => proptest::collection::vec(any::<u8>(), 0..6),
  ]
}

fn finding() -> impl Strategy<Value = (u8, Vec<u8>, u32)> {
  (0u8..3, status(), 0u32..4)
}

fn findings() -> impl Strategy<Value = Vec<(u8, Vec<u8>, u32)>> {
  prop_oneof![
    // 数えない結果が1つだけの並び。自由に選ぶと、数えない結果だけの並びがほとんど選ばれない。
    1 => (status(), 0u32..4).prop_map(|(status, id)| {
      let status = if status == b"FAIL" { b"PASS".to_vec() } else { status };
      vec![(1, status, id)]
    }),
    3 => proptest::collection::vec(finding(), 0..8),
  ]
}

/// A log made of pieces of the patterns, digits, and noise, so that matches and near misses are common.
fn log() -> impl Strategy<Value = Vec<u8>> {
  let piece = prop_oneof![
    Just(b"[ok] No violation found (".to_vec()),
    Just(b"ms)".to_vec()),
    Just(b"[Veil] Explored ".to_vec()),
    Just(b" states.".to_vec()),
    Just(b"\"elapsedMs\":".to_vec()),
    Just(b"\n".to_vec()),
    Just(b" ".to_vec()),
    "[0-9]{1,4}".prop_map(String::into_bytes),
    proptest::collection::vec(any::<u8>(), 0..4),
  ];
  proptest::collection::vec(piece, 0..12).prop_map(|pieces| pieces.concat())
}

proptest! {
  #[test]
  fn a_finding_counts_as_the_reference_says((section, status, id) in finding()) {
    let finding = Finding::new(section_of(section), &status, id);
    prop_assert_eq!(finding.counted(), counted_reference(section, &status));
    prop_assert_eq!(finding.status_fail, status == b"FAIL");
  }

  #[test]
  fn the_verdict_and_the_counts_match_the_reference(nonempty in any::<bool>(), raw in findings()) {
    let findings: Vec<Finding> =
      raw.iter().map(|(section, status, id)| Finding::new(section_of(*section), status, *id)).collect();
    let counted: Vec<u32> =
      raw.iter().filter(|(section, status, _)| counted_reference(*section, status)).map(|(_, _, id)| *id).collect();
    let expected = if !nonempty { "MissingReport" } else if counted.is_empty() { "Clean" } else { "Found" };
    prop_assert_eq!(verdict_name(trivy::decide(nonempty, &findings)), expected);
    prop_assert_eq!(trivy::any_counted(&findings), !counted.is_empty());
    for id in 0..4 {
      prop_assert_eq!(trivy::occurrences(&findings, id), counted.iter().filter(|counted| **counted == id).count());
    }
  }

  #[test]
  fn the_changes_decision_matches_the_reference(
    event in prop_oneof![3 => Just(b"schedule".to_vec()), 1 => Just(b"workflow_dispatch".to_vec()),
      1 => proptest::collection::vec(any::<u8>(), 0..10)],
    current in "[ab]{0,2}",
    previous in prop_oneof![Just(None), "[ab]{0,2}".prop_map(Some)],
  ) {
    let previous_bytes = previous.as_deref().map(str::as_bytes);
    let expected = if event != b"schedule" {
      "NotScheduled"
    } else {
      match previous_bytes {
        | None => "ObservePrevious",
        | Some(previous) if previous == current.as_bytes() => "Unchanged",
        | Some(_) => "Moved",
      }
    };
    prop_assert_eq!(step_name(weekly::decide(&event, current.as_bytes(), previous_bytes)), expected);
  }

  #[test]
  fn the_numbers_of_the_log_are_the_last_matches(log in log()) {
    prop_assert_eq!(weekly::checker_ms(&log), last_number_reference(&log, b"[ok] No violation found (", b"ms)"));
    prop_assert_eq!(weekly::explored_states(&log), last_number_reference(&log, b"[Veil] Explored ", b" states."));
    prop_assert_eq!(weekly::explore_ms(&log), last_number_reference(&log, b"\"elapsedMs\":", b""));
  }

  #[test]
  fn the_marker_is_found_anywhere_in_the_line(
    before in proptest::collection::vec(any::<u8>(), 0..6),
    marker in prop_oneof![Just(&b"[Veil] Running Veil's model checker"[..]), Just(&b"[Veil] Running Veil's model"[..])],
    after in proptest::collection::vec(any::<u8>(), 0..6),
  ) {
    let line = [&before[..], marker, &after[..]].concat();
    let pattern = b"[Veil] Running Veil's model checker";
    let expected = line.windows(pattern.len()).any(|window| window == pattern);
    prop_assert_eq!(weekly::starts_checker(&line), expected);
  }

  #[test]
  fn the_time_splits_as_the_shell_arithmetic(start in any::<i64>(), checker in proptest::option::of(any::<i64>()),
    end in any::<i64>()) {
    let durations = Durations::of(start, checker, end);
    prop_assert_eq!(durations.total, end.checked_sub(start));
    prop_assert_eq!(durations.build, checker.and_then(|checker| checker.checked_sub(start)));
    prop_assert_eq!(durations.check, checker.and_then(|checker| end.checked_sub(checker)));
  }

  #[test]
  fn the_issue_names_a_job_as_the_reference_says(
    result in prop_oneof![Just(b"failure".to_vec()), Just(b"cancelled".to_vec()), Just(b"success".to_vec()),
      proptest::collection::vec(any::<u8>(), 0..10)],
  ) {
    prop_assert_eq!(weekly::failed(&result), result == b"failure" || result == b"cancelled");
  }
}
