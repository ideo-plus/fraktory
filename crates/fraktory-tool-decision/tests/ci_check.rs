//! Unit and property-based tests for `fraktory_tool_decision::workflow::ci_check` and
//! `fraktory_tool_decision::workflow::merge_group_first_parent`.

use fraktory_tool_decision::workflow::{
  ci_check::{
    decide_ci_concurrency, decide_main_pr_ci_concurrency, decide_syn_check_base, decide_syn_check_guard,
    elapsed_seconds, enqueue_push_main, exceeds_time_margin, finish_push_main, has_syn_check_suppression,
    should_run_ci_job, CiJob, ConcurrencyGroupKind, DispatchJobFilter, PushMainQueueState, SynCheckBasePlan,
    SynCheckGuardVerdict,
  },
  merge_group_first_parent,
};
use proptest::prelude::*;

const ZERO_SHA: &[u8] = b"0000000000000000000000000000000000000000";
const BASE_SHA: &[u8] = b"1111111111111111111111111111111111111111";
const HEAD_SHA: &[u8] = b"2222222222222222222222222222222222222222";
const OTHER_SHA: &[u8] = b"3333333333333333333333333333333333333333";

#[test]
fn merge_group_first_parent_accepts_direct_and_ancestor_first_parent() {
  assert!(merge_group_first_parent(HEAD_SHA, BASE_SHA, HEAD_SHA, BASE_SHA));
  let chain = b"3333333333333333333333333333333333333333\n1111111111111111111111111111111111111111\n4444444444444444444444444444444444444444\n";
  assert!(merge_group_first_parent(HEAD_SHA, BASE_SHA, HEAD_SHA, chain));
}

#[test]
fn merge_group_first_parent_rejects_mismatches_and_missing_base() {
  assert!(!merge_group_first_parent(HEAD_SHA, b"", HEAD_SHA, BASE_SHA));
  assert!(!merge_group_first_parent(HEAD_SHA, BASE_SHA, b"", BASE_SHA));
  assert!(!merge_group_first_parent(OTHER_SHA, BASE_SHA, HEAD_SHA, BASE_SHA));
  assert!(!merge_group_first_parent(HEAD_SHA, BASE_SHA, HEAD_SHA, OTHER_SHA));
  assert!(!merge_group_first_parent(HEAD_SHA, BASE_SHA, HEAD_SHA, b""));
  // Prefix / substring must not match.
  let prefix_line = b"1111111111111111111111111111111111111111extra\n";
  assert!(!merge_group_first_parent(HEAD_SHA, BASE_SHA, HEAD_SHA, prefix_line));
}

#[test]
fn main_pr_ci_concurrency_never_cancels_merge_group_and_isolates_reruns() {
  let mg1 = decide_main_pr_ci_concurrency(b"merge_group", b"checks_requested", 1);
  assert_eq!(mg1.group, ConcurrencyGroupKind::MainPrCiMergeGroup);
  assert!(!mg1.cancel_in_progress);

  // Even if action were somehow synchronize, merge_group never cancels.
  let mg_sync = decide_main_pr_ci_concurrency(b"merge_group", b"synchronize", 2);
  assert_eq!(mg_sync.group, ConcurrencyGroupKind::MainPrCiMergeGroup);
  assert!(!mg_sync.cancel_in_progress);

  // PR first attempt synchronize cancels older PR run.
  let pr_sync = decide_main_pr_ci_concurrency(b"pull_request", b"synchronize", 1);
  assert_eq!(pr_sync.group, ConcurrencyGroupKind::MainPrCiPullRequest);
  assert!(pr_sync.cancel_in_progress);

  // PR opened / reopened does not cancel.
  let pr_open = decide_main_pr_ci_concurrency(b"pull_request", b"opened", 1);
  assert_eq!(pr_open.group, ConcurrencyGroupKind::MainPrCiPullRequest);
  assert!(!pr_open.cancel_in_progress);

  // PR re-run takes an isolated group so it never cancels the head run.
  let pr_rerun = decide_main_pr_ci_concurrency(b"pull_request", b"synchronize", 2);
  assert_eq!(pr_rerun.group, ConcurrencyGroupKind::MainPrCiIsolatedRun);
}

#[test]
fn ci_concurrency_serializes_push_main_and_never_interferes_with_workflow_call() {
  let push_main = decide_ci_concurrency(true, b"push", true, b"", 1);
  assert_eq!(push_main.group, ConcurrencyGroupKind::CiPushMain);
  assert!(!push_main.cancel_in_progress);

  let push_main_rerun = decide_ci_concurrency(true, b"push", true, b"", 2);
  assert_eq!(push_main_rerun.group, ConcurrencyGroupKind::CiIsolatedRun);
  assert!(!push_main_rerun.cancel_in_progress);

  // workflow_call from main-pr-ci.yml (workflow_is_ci == false) always isolates and never cancels.
  let caller_pr_sync = decide_ci_concurrency(false, b"pull_request", false, b"synchronize", 1);
  assert_eq!(caller_pr_sync.group, ConcurrencyGroupKind::CiIsolatedRun);
  assert!(!caller_pr_sync.cancel_in_progress);

  let caller_push = decide_ci_concurrency(false, b"push", true, b"", 1);
  assert_eq!(caller_push.group, ConcurrencyGroupKind::CiIsolatedRun);
  assert!(!caller_push.cancel_in_progress);
}

#[test]
fn push_main_queue_keeps_one_running_and_replaces_intermediate_pending() {
  let s1 = enqueue_push_main(PushMainQueueState::IDLE, 101);
  assert_eq!(s1, PushMainQueueState::new(Some(101), None, 0));

  let s2 = enqueue_push_main(s1, 102);
  assert_eq!(s2, PushMainQueueState::new(Some(101), Some(102), 0));

  // Third rapid push keeps 101 running and replaces 102 with 103.
  let s3 = enqueue_push_main(s2, 103);
  assert_eq!(s3, PushMainQueueState::new(Some(101), Some(103), 1));

  // Finishing 101 promotes 103 to running.
  let s4 = finish_push_main(s3);
  assert_eq!(s4, PushMainQueueState::new(Some(103), None, 1));
}

#[test]
fn workflow_dispatch_job_selection_does_not_affect_workflow_call_or_push() {
  // Direct CI workflow_dispatch filters strictly by inputs.jobs.
  assert!(should_run_ci_job(CiJob::Check, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(!should_run_ci_job(CiJob::Quint, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(!should_run_ci_job(CiJob::Veil, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(!should_run_ci_job(CiJob::Aislop, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(!should_run_ci_job(CiJob::Lean, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(!should_run_ci_job(CiJob::QntMutants, true, b"workflow_dispatch", false, DispatchJobFilter::Check));
  assert!(should_run_ci_job(CiJob::Quint, true, b"workflow_dispatch", false, DispatchJobFilter::Quint));
  assert!(!should_run_ci_job(CiJob::Check, true, b"workflow_dispatch", false, DispatchJobFilter::Quint));
  assert!(should_run_ci_job(CiJob::Veil, true, b"workflow_dispatch", false, DispatchJobFilter::Veil));
  assert!(!should_run_ci_job(CiJob::Quint, true, b"workflow_dispatch", false, DispatchJobFilter::Veil));
  assert_eq!(DispatchJobFilter::parse(b"quint"), DispatchJobFilter::Quint);
  assert_eq!(DispatchJobFilter::parse(b"veil"), DispatchJobFilter::Veil);
  assert!(!should_run_ci_job(CiJob::Check, true, b"workflow_dispatch", false, DispatchJobFilter::Invalid));

  // Lean Cache Keepalive (workflow_is_ci == false, lean_only == true) via workflow_dispatch still runs Lean.
  assert!(should_run_ci_job(CiJob::Lean, false, b"workflow_dispatch", true, DispatchJobFilter::Invalid));
  assert!(!should_run_ci_job(CiJob::Check, false, b"workflow_dispatch", true, DispatchJobFilter::All));
  assert!(!should_run_ci_job(CiJob::Quint, false, b"workflow_dispatch", true, DispatchJobFilter::All));
  assert!(!should_run_ci_job(CiJob::Veil, false, b"workflow_dispatch", true, DispatchJobFilter::All));

  // merge_group via workflow_call skips qnt-mutants and runs check/quint/veil/aislop/lean.
  assert!(should_run_ci_job(CiJob::Check, false, b"merge_group", false, DispatchJobFilter::Invalid));
  assert!(should_run_ci_job(CiJob::Quint, false, b"merge_group", false, DispatchJobFilter::Invalid));
  assert!(should_run_ci_job(CiJob::Veil, false, b"merge_group", false, DispatchJobFilter::Invalid));
  assert!(!should_run_ci_job(CiJob::QntMutants, false, b"merge_group", false, DispatchJobFilter::All));
}

#[test]
fn syn_check_base_plan_and_guard_cover_all_four_events() {
  assert_eq!(decide_syn_check_base(b"pull_request", BASE_SHA, b"", b"", b""), SynCheckBasePlan::ComparePullRequest);
  assert_eq!(decide_syn_check_base(b"pull_request", ZERO_SHA, b"", b"", b""), SynCheckBasePlan::MissingBase);
  assert_eq!(decide_syn_check_base(b"merge_group", b"", BASE_SHA, b"", b""), SynCheckBasePlan::CompareMergeGroup);
  assert_eq!(decide_syn_check_base(b"merge_group", b"", b"", b"", b""), SynCheckBasePlan::MissingBase);
  assert_eq!(decide_syn_check_base(b"push", b"", b"", BASE_SHA, b""), SynCheckBasePlan::ComparePushBefore);
  assert_eq!(decide_syn_check_base(b"push", b"", b"", ZERO_SHA, b""), SynCheckBasePlan::SkipBaseDiff);
  assert_eq!(
    decide_syn_check_base(b"workflow_dispatch", b"", b"", b"", BASE_SHA),
    SynCheckBasePlan::CompareDispatchBase
  );
  assert_eq!(decide_syn_check_base(b"workflow_dispatch", b"", b"", b"", b""), SynCheckBasePlan::SkipBaseDiff);

  assert_eq!(
    decide_syn_check_guard(true, SynCheckBasePlan::SkipBaseDiff, true, true, 0, 0),
    SynCheckGuardVerdict::SuppressionForbidden
  );
  assert_eq!(
    decide_syn_check_guard(false, SynCheckBasePlan::ComparePullRequest, true, true, 1, 0),
    SynCheckGuardVerdict::BaseRuleViolations
  );
  assert_eq!(
    decide_syn_check_guard(false, SynCheckBasePlan::SkipBaseDiff, false, false, 0, 0),
    SynCheckGuardVerdict::PassSkippedBase
  );
}

#[test]
fn syn_check_suppression_detector_catches_all_comment_forms() {
  assert!(has_syn_check_suppression(concat!("// ", "syn-check", ": allow(type-per-file)\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("///   ", "SYN-CHECK", ": disable\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("//// ", "syn-check", ": allow\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("//! ", "syn-check", ": ignore\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/* ", "syn-check", ": allow */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/** ", "syn-check", ": allow */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/*** ", "syn-check", ": allow */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/**** ", "syn-check", ": allow */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/*! ", "syn-check", ": allow */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/*\n * ", "syn-check", ": allow\n */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("/*\n ** ", "syn-check", ": allow\n */\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("  \t ", "syn-check", ": allow\n").as_bytes()));
  // String literals must not trigger false positives, while trailing comments after string literals must still trigger.
  assert!(!has_syn_check_suppression(concat!("let s = \"// ", "syn-check", ": allow\";\n").as_bytes()));
  assert!(!has_syn_check_suppression(concat!("let s = \"/* ", "syn-check", ": allow */\";\n").as_bytes()));
  assert!(!has_syn_check_suppression(concat!("let s = \"escaped \\\" // ", "syn-check", ": allow\";\n").as_bytes()));
  assert!(has_syn_check_suppression(concat!("let s = \"ok\"; // ", "syn-check", ": allow\n").as_bytes()));
  assert!(!has_syn_check_suppression(b"// Normal comment about syn-check without colon.\n"));
  assert!(!has_syn_check_suppression(b"fn syn_check_helper() {}\n"));
}

#[test]
fn time_margin_threshold_is_eighty_percent() {
  assert_eq!(elapsed_seconds(100, 1300), 1200);
  assert_eq!(elapsed_seconds(200, 100), 0);
  assert!(!exceeds_time_margin(1200, 25));
  assert!(exceeds_time_margin(1201, 25));
  assert!(!exceeds_time_margin(100, 0));
  assert!(!exceeds_time_margin(u64::MAX, u64::MAX));
}

proptest! {
  #[test]
  fn main_pr_ci_merge_group_never_cancels_for_any_action_and_attempt(
    action in prop_oneof![Just(&b"opened"[..]), Just(&b"synchronize"[..]), Just(&b"checks_requested"[..]), Just(&b""[..])],
    attempt in 0u32..10,
  ) {
    let decision = decide_main_pr_ci_concurrency(b"merge_group", action, attempt);
    prop_assert_eq!(decision.group, ConcurrencyGroupKind::MainPrCiMergeGroup);
    prop_assert!(!decision.cancel_in_progress);
  }

  #[test]
  fn ci_workflow_call_never_interferes_with_any_group(
    event in prop_oneof![Just(&b"push"[..]), Just(&b"pull_request"[..]), Just(&b"merge_group"[..]), Just(&b"workflow_dispatch"[..])],
    ref_is_main in any::<bool>(),
    action in prop_oneof![Just(&b"synchronize"[..]), Just(&b"opened"[..]), Just(&b""[..])],
    attempt in 0u32..5,
  ) {
    let decision = decide_ci_concurrency(false, event, ref_is_main, action, attempt);
    prop_assert_eq!(decision.group, ConcurrencyGroupKind::CiIsolatedRun);
    prop_assert!(!decision.cancel_in_progress);
  }

  #[test]
  fn push_main_queue_never_cancels_running_run(
    running in any::<u32>(),
    pending in any::<Option<u32>>(),
    replaced in 0u32..1000,
    incoming in any::<u32>(),
  ) {
    let state = PushMainQueueState::new(Some(running), pending, replaced);
    let next = enqueue_push_main(state, incoming);
    prop_assert_eq!(next.running, Some(running));
    prop_assert_eq!(next.pending, Some(incoming));
    if pending.is_some() {
      prop_assert_eq!(next.replaced_count, replaced + 1);
    } else {
      prop_assert_eq!(next.replaced_count, replaced);
    }
  }

  #[test]
  fn exceeds_time_margin_matches_strict_eighty_percent(
    elapsed in 0u64..100_000,
    timeout_minutes in 1u64..1_000,
  ) {
    prop_assert_eq!(exceeds_time_margin(elapsed, timeout_minutes), elapsed * 5 > timeout_minutes * 60 * 4);
  }
}
