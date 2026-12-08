//! Unit, property, and negative-control tests for `fraktory_tool_decision::workflow::bug_pr_mbt`.

use fraktory_tool_decision::{
  local_gate::evidence::SinceVerdict,
  workflow::bug_pr_mbt::{
    decide_bug_pr, decide_shift_left, decide_triage, next_closing_issue_ref, BugPrOutcome, EventKind, ShiftLeftInput,
    ShiftLeftStage, ShiftLeftVerdict, TriageDecision, TriageInput,
  },
};

const REPO: &[u8] = b"ideo-plus/fraktory";

fn extract_all(body: &str, repo: &[u8]) -> Vec<u64> {
  let bytes = body.as_bytes();
  let mut out = Vec::new();
  let mut start = 0usize;
  while let Some(found) = next_closing_issue_ref(bytes, repo, start) {
    out.push(found.issue_number);
    start = found.next_pos;
  }
  out
}

#[test]
fn event_kind_parse_recognises_known_and_unknown_events() {
  assert_eq!(EventKind::parse(b"pull_request"), EventKind::PullRequest);
  assert_eq!(EventKind::parse(b"merge_group"), EventKind::MergeGroup);
  assert_eq!(EventKind::parse(b"workflow_dispatch"), EventKind::WorkflowDispatch);
  assert_eq!(EventKind::parse(b"push"), EventKind::Other);
  assert_eq!(EventKind::parse(b""), EventKind::Other);
}

#[test]
fn triage_skips_non_bug_pr_and_merge_group_cleanly() {
  let non_bug_pr = TriageInput::new(EventKind::PullRequest, true, false, 0, false, SinceVerdict::Enforce, false);
  assert_eq!(decide_triage(non_bug_pr), TriageDecision::SkipNonBug);
  assert!(!decide_triage(non_bug_pr).should_judge());
  assert!(decide_triage(non_bug_pr).exits_cleanly());

  let non_bug_mg = TriageInput::new(EventKind::MergeGroup, true, false, 0, false, SinceVerdict::Enforce, false);
  assert_eq!(decide_triage(non_bug_mg), TriageDecision::SkipNonBug);
  assert_eq!(decide_bug_pr(decide_triage(non_bug_mg), 0), BugPrOutcome::Skip);
  assert_eq!(decide_bug_pr(decide_triage(non_bug_mg), 0).exit_code(), 0);
}

#[test]
fn triage_enforces_cutoff_and_fail_closed_rules() {
  let grandfathered =
    TriageInput::new(EventKind::PullRequest, true, true, 1, false, SinceVerdict::Grandfathered, false);
  assert_eq!(decide_triage(grandfathered), TriageDecision::SkipGrandfathered);
  assert_eq!(decide_bug_pr(decide_triage(grandfathered), 1).exit_code(), 0);

  let enforced = TriageInput::new(EventKind::PullRequest, true, false, 1, false, SinceVerdict::Enforce, false);
  assert_eq!(decide_triage(enforced), TriageDecision::Judge);
  assert_eq!(decide_bug_pr(decide_triage(enforced), 1), BugPrOutcome::FailShiftLeft);
  assert_eq!(decide_bug_pr(decide_triage(enforced), 1).exit_code(), 1);
  assert_eq!(decide_bug_pr(decide_triage(enforced), 0), BugPrOutcome::Pass);
  assert_eq!(decide_bug_pr(decide_triage(enforced), 0).exit_code(), 0);

  let invalid_ts =
    TriageInput::new(EventKind::PullRequest, true, false, 0, false, SinceVerdict::InvalidTimestamp, false);
  assert_eq!(decide_triage(invalid_ts), TriageDecision::FailInvalidTimestamp);
  assert_eq!(decide_bug_pr(decide_triage(invalid_ts), 0).exit_code(), 2);

  let api_err = TriageInput::new(EventKind::MergeGroup, true, false, 0, false, SinceVerdict::Enforce, true);
  assert_eq!(decide_triage(api_err), TriageDecision::FailApiError);
  assert_eq!(decide_bug_pr(decide_triage(api_err), 0).exit_code(), 2);
}

#[test]
fn shift_left_stage_parse_accepts_all_seven_stages_and_rejects_others() {
  assert_eq!(ShiftLeftStage::parse("設計".as_bytes()), Some(ShiftLeftStage::Design));
  assert_eq!(ShiftLeftStage::parse(b"Spec"), Some(ShiftLeftStage::Spec));
  assert_eq!(ShiftLeftStage::parse(b"Quint"), Some(ShiftLeftStage::Quint));
  assert_eq!(ShiftLeftStage::parse("静的検査".as_bytes()), Some(ShiftLeftStage::StaticAnalysis));
  assert_eq!(ShiftLeftStage::parse("試験の強さ".as_bytes()), Some(ShiftLeftStage::TestStrength));
  assert_eq!(ShiftLeftStage::parse("レビュー".as_bytes()), Some(ShiftLeftStage::Review));
  assert_eq!(ShiftLeftStage::parse("CI・運用".as_bytes()), Some(ShiftLeftStage::CiOps));
  assert_eq!(ShiftLeftStage::parse(b"spec"), None);
  assert_eq!(ShiftLeftStage::parse(b""), None);
  assert_eq!(ShiftLeftStage::parse("その他".as_bytes()), None);
}

#[test]
fn shift_left_verdict_covers_all_pass_and_fail_cases() {
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(false, 1, true, true, true, false, false)),
    ShiftLeftVerdict::FailMissingHeading
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 0, true, true, true, false, false)),
    ShiftLeftVerdict::FailMissingStage
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 2, true, true, true, false, false)),
    ShiftLeftVerdict::FailDuplicateStage
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 1, false, true, true, false, false)),
    ShiftLeftVerdict::FailInvalidStage
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 1, true, true, true, true, true)),
    ShiftLeftVerdict::FailConflictingCheckAndReason
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 1, true, false, false, false, false)),
    ShiftLeftVerdict::FailMissingCheckAndReason
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 1, true, true, false, false, false)),
    ShiftLeftVerdict::FailInvalidCheckEvidence
  );
  assert_eq!(
    decide_shift_left(ShiftLeftInput::new(true, 1, true, false, false, true, false)),
    ShiftLeftVerdict::FailInvalidReason
  );

  let ok_check = decide_shift_left(ShiftLeftInput::new(true, 1, true, true, true, false, false));
  assert_eq!(ok_check, ShiftLeftVerdict::PassWithCheck);
  assert!(ok_check.passes());

  let ok_reason = decide_shift_left(ShiftLeftInput::new(true, 1, true, false, false, true, true));
  assert_eq!(ok_reason, ShiftLeftVerdict::PassWithReason);
  assert!(ok_reason.passes());
}

#[test]
fn issue_ref_extracts_standard_closing_keywords_case_insensitively() {
  let body = "Closes #135\nfixes: #42\nRESOLVES #7, close #8, fixed #9, resolved: #10";
  assert_eq!(extract_all(body, REPO), vec![135, 42, 7, 8, 9, 10]);
}

#[test]
fn issue_ref_extracts_same_repo_full_url_and_rejects_other_repo_url() {
  let body = "\
Closes https://github.com/ideo-plus/fraktory/issues/123
Fixes http://github.com/IDEO-PLUS/FRAKTORY/issues/456/
Resolves https://github.com/ideo-plus/fraktor-rs/issues/924
Closes ideo-plus/fraktory#789
Closes ideo-plus/fraktor-rs#999
";
  assert_eq!(extract_all(body, REPO), vec![123, 456, 789]);
}

#[test]
fn issue_ref_ignores_backtick_inline_code_and_fenced_code_blocks_and_html_comments() {
  let body = "\
Inline single backticks: `Closes #101` and `Fixes https://github.com/ideo-plus/fraktory/issues/102`.
Inline double backticks: ``Resolves #103`` and ``Closes ideo-plus/fraktory#104``.

```markdown
Closes #201
Fixes https://github.com/ideo-plus/fraktory/issues/202
```

~~~text
Resolves #203
~~~

<!--
Closes #301
-->

Real reference outside code: Closes #135.
";
  assert_eq!(extract_all(body, REPO), vec![135]);
}

#[test]
fn issue_ref_rejects_word_boundary_and_malformed_numbers() {
  let body = "encloses #11\nCloses#12\nCloses #13abc\nCloses #0\nCloses #\n";
  assert_eq!(extract_all(body, REPO), Vec::<u64>::new());
}

#[test]
fn issue_ref_ignores_block_quoted_fences_and_keeps_stray_backtick_inside_paragraph() {
  let body = "\
> ~~~text
> Closes #401
> ~~~

~~~text
> ~~~
Closes #403
~~~

A stray ` marker in paragraph one

Closes #402

Trailing ` marker in paragraph three
";
  assert_eq!(extract_all(body, REPO), vec![402]);
}

proptest::proptest! {
  #[test]
  fn issue_ref_parser_never_panics_and_makes_strict_progress(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..128)) {
    let mut start = 0usize;
    while let Some(found) = next_closing_issue_ref(&bytes, REPO, start) {
      assert!(found.issue_number > 0);
      assert!(found.next_pos > start);
      assert!(found.next_pos <= bytes.len());
      start = found.next_pos;
    }
  }

  #[test]
  fn backtick_wrapped_closing_ref_is_never_extracted(num in 1u64..100_000) {
    let body = format!("Note: `Closes #{num}` and ``Fixes https://github.com/ideo-plus/fraktory/issues/{num}``");
    assert_eq!(extract_all(&body, REPO), Vec::<u64>::new());
  }
}
