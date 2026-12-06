//! Tests of the merge decision. The property tests state the same properties as the Lean proofs in
//! `verification/lean/FraktoryVerification/Tooling/MergePr.lean`, so that a broken decision fails both.

use fraktory_tool_decision::merge_pr::{
  decide, Activity, ActivitySource, AutoMerge, Bucket, CheckState, CommitId, Need, Observations, Outcome, PlainMerge,
  PullRequest, Reason, Reevaluation, Request, RequiredCheck, RequiredChecks, ReviewThreads, RunConclusion, Step,
  MAX_REVIEW_THREADS,
};
use proptest::{option, prelude::*};

const HEAD: CommitId = CommitId([7; 20]);

/// Commit ids that are equal, differ in every byte, or differ only in the first or the last byte.
fn commit_id() -> impl Strategy<Value = CommitId> {
  let mut first = HEAD;
  first.0[0] = 8;
  let mut last = HEAD;
  last.0[19] = 8;
  prop_oneof![Just(HEAD), Just(CommitId([0; 20])), Just(first), Just(last), any::<[u8; 20]>().prop_map(CommitId)]
}

fn check_state() -> impl Strategy<Value = CheckState> {
  prop_oneof![Just(CheckState::NotFinished), Just(CheckState::Failed), Just(CheckState::Passed)]
}

fn small_count() -> impl Strategy<Value = u64> {
  prop_oneof![0..=3_u64, 98..=102_u64, Just(u64::MAX)]
}

fn reevaluation() -> impl Strategy<Value = Reevaluation> {
  let conclusion = prop_oneof![Just(RunConclusion::Success), Just(RunConclusion::Failure), Just(RunConclusion::Other)];
  prop_oneof![
    Just(Reevaluation::DispatchFailed),
    Just(Reevaluation::RunUnidentified),
    Just(Reevaluation::RunUnreadable),
    Just(Reevaluation::TimedOut),
    (conclusion, any::<bool>())
      .prop_map(|(conclusion, created_at_readable)| Reevaluation::Completed { conclusion, created_at_readable }),
  ]
}

fn activity() -> impl Strategy<Value = Activity> {
  prop_oneof![
    Just(Activity::Unreadable(ActivitySource::IssueComments)),
    Just(Activity::Unreadable(ActivitySource::ReviewComments)),
    Just(Activity::Unreadable(ActivitySource::Reviews)),
    small_count().prop_map(Activity::Count),
  ]
}

fn auto_merge() -> impl Strategy<Value = AutoMerge> {
  prop_oneof![
    Just(AutoMerge::Rejected),
    (any::<bool>(), any::<bool>(), any::<bool>()).prop_map(|(merged, in_queue, auto_merge_enabled)| {
      AutoMerge::Accepted { merged, in_queue, auto_merge_enabled }
    }),
  ]
}

fn plain_merge() -> impl Strategy<Value = PlainMerge> {
  prop_oneof![Just(PlainMerge::Rejected), Just(PlainMerge::Unconfirmed), Just(PlainMerge::Merged)]
}

fn request() -> impl Strategy<Value = Request> {
  (any::<bool>(), any::<bool>()).prop_map(|(dry_run, number_given)| Request { dry_run, number_given })
}

/// Any observations, with each field independently observed or not. Most generated cases stop early, so
/// `passing_observations` covers the later checks.
fn observations() -> impl Strategy<Value = Observations> {
  (
    option::of(prop_oneof![
      Just(PullRequest::Unreadable),
      commit_id().prop_map(|head| PullRequest::Open { head }),
      Just(PullRequest::NotOpen),
    ]),
    option::of(commit_id()),
    option::of(
      (check_state(), check_state())
        .prop_map(|(ci_gate, unresolved_comments)| RequiredChecks { ci_gate, unresolved_comments }),
    ),
    option::of((small_count(), small_count()).prop_map(|(total, unresolved)| ReviewThreads { total, unresolved })),
    option::of(reevaluation()),
    option::of(activity()),
    option::of(auto_merge()),
    option::of(plain_merge()),
  )
    .prop_map(
      |(pull_request, local_head, required_checks, review_threads, reevaluation, activity, auto_merge, plain_merge)| {
        Observations {
          pull_request,
          local_head,
          required_checks,
          review_threads,
          reevaluation,
          activity,
          auto_merge,
          plain_merge,
        }
      },
    )
}

/// Observations in which every check before the merge passes, with one field replaced at random, so that the later
/// checks and the merge are reached often.
fn passing_observations() -> impl Strategy<Value = Observations> {
  (observations(), 0..8_usize).prop_map(|(random, keep)| {
    let mut passing = passing();
    match keep {
      | 0 => passing.pull_request = random.pull_request,
      | 1 => passing.local_head = random.local_head,
      | 2 => passing.required_checks = random.required_checks,
      | 3 => passing.review_threads = random.review_threads,
      | 4 => passing.reevaluation = random.reevaluation,
      | 5 => passing.activity = random.activity,
      | 6 => passing.auto_merge = random.auto_merge,
      | _ => passing.plain_merge = random.plain_merge,
    }
    passing
  })
}

fn any_observations() -> impl Strategy<Value = Observations> {
  prop_oneof![observations(), passing_observations()]
}

/// Every check before the merge passes; the merge itself is not observed yet.
const fn passing() -> Observations {
  Observations {
    pull_request: Some(PullRequest::Open { head: HEAD }),
    local_head: Some(HEAD),
    required_checks: Some(RequiredChecks { ci_gate: CheckState::Passed, unresolved_comments: CheckState::Passed }),
    review_threads: Some(ReviewThreads { total: 3, unresolved: 0 }),
    reevaluation: Some(Reevaluation::Completed { conclusion: RunConclusion::Success, created_at_readable: true }),
    activity: Some(Activity::Count(0)),
    auto_merge: None,
    plain_merge: None,
  }
}

/// The checks before the merge, as the Lean proofs state them.
fn passes_before_merge(request: Request, o: &Observations) -> bool {
  let Some(PullRequest::Open { head }) = o.pull_request else {
    return false;
  };
  (request.number_given || o.local_head == Some(head))
    && o.required_checks
      == Some(RequiredChecks { ci_gate: CheckState::Passed, unresolved_comments: CheckState::Passed })
    && matches!(o.review_threads, Some(ReviewThreads { total, unresolved: 0 }) if total <= MAX_REVIEW_THREADS)
    && o.reevaluation == Some(Reevaluation::Completed { conclusion: RunConclusion::Success, created_at_readable: true })
    && o.activity == Some(Activity::Count(0))
}

/// The merge was confirmed: `--auto` merged it, or the plain merge after a refused `--auto` merged it.
fn merge_confirmed(o: &Observations) -> bool {
  matches!(o.auto_merge, Some(AutoMerge::Accepted { merged: true, .. }))
    || (o.auto_merge == Some(AutoMerge::Rejected) && o.plain_merge == Some(PlainMerge::Merged))
}

fn outcome_of(step: Step) -> Option<Outcome> {
  match step {
    | Step::Finish(reason) => Some(reason.outcome()),
    | Step::Observe(_) => None,
  }
}

/// The commit a merge is pinned to, when the step asks for a merge.
const fn merge_head(step: Step) -> Option<CommitId> {
  match step {
    | Step::Observe(Need::AutoMerge { head } | Need::PlainMerge { head }) => Some(head),
    | _ => None,
  }
}

fn is_merge(step: Step) -> bool {
  merge_head(step).is_some()
}

fn not_yet_observed(need: Need, o: &Observations) -> bool {
  match need {
    | Need::PullRequest => o.pull_request.is_none(),
    | Need::LocalHead => o.local_head.is_none(),
    | Need::RequiredChecks => o.required_checks.is_none(),
    | Need::ReviewThreads => o.review_threads.is_none(),
    | Need::Reevaluation => o.reevaluation.is_none(),
    | Need::ActivityAfterReevaluation => o.activity.is_none(),
    | Need::AutoMerge { .. } => o.auto_merge.is_none(),
    | Need::PlainMerge { .. } => o.plain_merge.is_none(),
  }
}

/// Fills the needed field from `answers`, as the caller does.
fn record(need: Need, o: &mut Observations, answers: &Observations) {
  match need {
    | Need::PullRequest => o.pull_request = answers.pull_request,
    | Need::LocalHead => o.local_head = answers.local_head,
    | Need::RequiredChecks => o.required_checks = answers.required_checks,
    | Need::ReviewThreads => o.review_threads = answers.review_threads,
    | Need::Reevaluation => o.reevaluation = answers.reevaluation,
    | Need::ActivityAfterReevaluation => o.activity = answers.activity,
    | Need::AutoMerge { .. } => o.auto_merge = answers.auto_merge,
    | Need::PlainMerge { .. } => o.plain_merge = answers.plain_merge,
  }
}

const NUMBER: Request = Request { dry_run: false, number_given: true };
const BRANCH: Request = Request { dry_run: false, number_given: false };

// [utest->req~tool-merge-pr-total~1]
#[test]
fn reads_in_the_order_of_the_shell_script() {
  let answers =
    Observations { auto_merge: Some(AutoMerge::Rejected), plain_merge: Some(PlainMerge::Merged), ..passing() };
  let mut o = Observations::NONE;
  let mut needs = Vec::new();
  let reason = loop {
    match decide(BRANCH, &o) {
      | Step::Finish(reason) => break reason,
      | Step::Observe(need) => {
        needs.push(need);
        record(need, &mut o, &answers);
      },
    }
  };
  assert_eq!(
    needs,
    [
      Need::PullRequest,
      Need::LocalHead,
      Need::RequiredChecks,
      Need::ReviewThreads,
      Need::Reevaluation,
      Need::ActivityAfterReevaluation,
      Need::AutoMerge { head: HEAD },
      Need::PlainMerge { head: HEAD },
    ]
  );
  assert_eq!(reason, Reason::Merged);
}

// [utest->req~tool-merge-pr-merge-gate~1]
#[test]
fn a_given_number_skips_the_local_head() {
  let o = Observations { local_head: None, ..passing() };
  assert_eq!(decide(NUMBER, &o), Step::Observe(Need::AutoMerge { head: HEAD }));
  assert_eq!(decide(BRANCH, &o), Step::Observe(Need::LocalHead));
}

// [utest->req~tool-merge-pr-merge-gate~1]
#[test]
fn a_local_head_that_differs_in_one_byte_is_a_mismatch() {
  let mut local_head = HEAD;
  local_head.0[19] = 0;
  let o = Observations { local_head: Some(local_head), ..passing() };
  assert_eq!(decide(BRANCH, &o), Step::Finish(Reason::HeadMismatch));
  assert!(HEAD.same(HEAD));
  assert!(!HEAD.same(local_head));
}

#[test]
fn dry_run_stops_before_the_merge() {
  let request = Request { dry_run: true, number_given: true };
  assert_eq!(decide(request, &passing()), Step::Finish(Reason::DryRunPassed));
  assert_eq!(Reason::DryRunPassed.outcome(), Outcome::Success);
}

// [utest->req~tool-merge-pr-retry~1]
#[test]
fn the_ci_gate_is_looked_at_before_the_comments_check() {
  let checks = |ci_gate, unresolved_comments| Observations {
    required_checks: Some(RequiredChecks { ci_gate, unresolved_comments }),
    ..passing()
  };
  assert_eq!(
    decide(NUMBER, &checks(CheckState::NotFinished, CheckState::Failed)),
    Step::Finish(Reason::CheckNotFinished(RequiredCheck::CiGate))
  );
  assert_eq!(
    decide(NUMBER, &checks(CheckState::Failed, CheckState::NotFinished)),
    Step::Finish(Reason::CheckFailed(RequiredCheck::CiGate))
  );
  assert_eq!(
    decide(NUMBER, &checks(CheckState::Passed, CheckState::NotFinished)),
    Step::Finish(Reason::CheckNotFinished(RequiredCheck::UnresolvedComments))
  );
}

#[test]
fn threads_over_one_page_fail_before_unresolved_threads() {
  let threads =
    |total, unresolved| Observations { review_threads: Some(ReviewThreads { total, unresolved }), ..passing() };
  assert_eq!(decide(NUMBER, &threads(101, 0)), Step::Finish(Reason::TooManyReviewThreads));
  assert_eq!(decide(NUMBER, &threads(101, 2)), Step::Finish(Reason::TooManyReviewThreads));
  assert_eq!(decide(NUMBER, &threads(100, 0)), Step::Observe(Need::AutoMerge { head: HEAD }));
  assert_eq!(decide(NUMBER, &threads(100, 1)), Step::Finish(Reason::UnresolvedReviewThreads));
}

#[test]
fn auto_merge_results() {
  let accepted = |merged, in_queue, auto_merge_enabled| Observations {
    auto_merge: Some(AutoMerge::Accepted { merged, in_queue, auto_merge_enabled }),
    ..passing()
  };
  assert_eq!(decide(NUMBER, &accepted(true, true, true)), Step::Finish(Reason::MergedByAutoMerge));
  assert_eq!(decide(NUMBER, &accepted(false, true, true)), Step::Finish(Reason::AddedToMergeQueue));
  assert_eq!(decide(NUMBER, &accepted(false, false, true)), Step::Finish(Reason::AutoMergeEnabled));
  assert_eq!(decide(NUMBER, &accepted(false, false, false)), Step::Finish(Reason::AutoMergeUnconfirmed));
  assert_eq!(Reason::AddedToMergeQueue.outcome(), Outcome::PartialSuccess);
  assert_eq!(Reason::AutoMergeUnconfirmed.outcome(), Outcome::Fail);
}

#[test]
fn reevaluation_results() {
  let run = |reevaluation| Observations { reevaluation: Some(reevaluation), ..passing() };
  let completed = |conclusion, created_at_readable| run(Reevaluation::Completed { conclusion, created_at_readable });
  assert_eq!(decide(NUMBER, &run(Reevaluation::TimedOut)), Step::Finish(Reason::ReevaluationTimedOut));
  assert_eq!(decide(NUMBER, &completed(RunConclusion::Failure, false)), Step::Finish(Reason::ReevaluationFailed));
  assert_eq!(decide(NUMBER, &completed(RunConclusion::Other, true)), Step::Finish(Reason::ReevaluationNotSuccessful));
  assert_eq!(
    decide(NUMBER, &completed(RunConclusion::Success, false)),
    Step::Finish(Reason::ReevaluationCreatedAtUnreadable)
  );
  assert_eq!(Reason::ReevaluationTimedOut.outcome(), Outcome::Retry);
  assert_eq!(Reason::ReevaluationNotSuccessful.outcome(), Outcome::Retry);
}

// [utest->req~tool-merge-pr-total~1]
#[test]
fn check_state_examples() {
  assert_eq!(CheckState::of(&[]), CheckState::NotFinished);
  assert_eq!(CheckState::of(&[Bucket::Pass]), CheckState::Passed);
  assert_eq!(CheckState::of(&[Bucket::Pass, Bucket::Other]), CheckState::Failed);
  assert_eq!(CheckState::of(&[Bucket::Other, Bucket::Pending]), CheckState::NotFinished);
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(4096))]

  // [utest->req~tool-merge-pr-merge-gate~1]
  // MergePr.lean の decide_success_spec。
  #[test]
  fn success_needs_every_check_and_a_confirmed_merge(request in request(), o in any_observations()) {
    if outcome_of(decide(request, &o)) == Some(Outcome::Success) {
      prop_assert!(passes_before_merge(request, &o));
      prop_assert!(request.dry_run || merge_confirmed(&o));
    }
  }

  // [utest->req~tool-merge-pr-merge-gate~1]
  // MergePr.lean の decide_merge_spec。
  #[test]
  fn merges_only_after_every_check(request in request(), o in any_observations()) {
    if is_merge(decide(request, &o)) {
      prop_assert!(passes_before_merge(request, &o));
      prop_assert!(!request.dry_run);
    }
  }

  // [utest->req~tool-merge-pr-head-pin~1]
  // MergePr.lean の decide_merge_head_spec。マージは、読んだ PR の HEAD に固定する。
  #[test]
  fn a_merge_is_pinned_to_the_head_that_was_read(request in request(), o in any_observations()) {
    if let Some(head) = merge_head(decide(request, &o)) {
      prop_assert_eq!(o.pull_request, Some(PullRequest::Open { head }));
    }
  }

  // [utest->req~tool-merge-pr-head-pin~1]
  // MergePr.lean の CommitId.same_spec。
  #[test]
  fn same_compares_every_byte(a in commit_id(), b in commit_id()) {
    prop_assert_eq!(a.same(b), a == b);
  }

  // [utest->req~tool-merge-pr-merge-gate~1]
  // MergePr.lean の decide_unresolved_spec。
  #[test]
  fn an_unresolved_thread_never_merges(request in request(), o in any_observations(), unresolved in 1..=u64::MAX) {
    let total = o.review_threads.map_or(0, |threads| threads.total);
    let o = Observations { review_threads: Some(ReviewThreads { total, unresolved }), ..o };
    let step = decide(request, &o);
    prop_assert!(!is_merge(step));
    prop_assert!(!matches!(outcome_of(step), Some(Outcome::Success | Outcome::PartialSuccess)));
  }

  // [utest->req~tool-merge-pr-retry~1]
  // MergePr.lean の decide_not_finished_spec。
  #[test]
  fn an_unfinished_check_without_a_failed_one_retries(
    request in request(),
    o in any_observations(),
    (ci_gate, unresolved_comments) in (check_state(), check_state())
      .prop_filter("one check not finished, none failed", |(a, b)| {
        (*a == CheckState::NotFinished || *b == CheckState::NotFinished)
          && *a != CheckState::Failed
          && *b != CheckState::Failed
      }),
  ) {
    let o = Observations {
      pull_request: Some(PullRequest::Open { head: HEAD }),
      local_head: Some(HEAD),
      required_checks: Some(RequiredChecks { ci_gate, unresolved_comments }),
      ..o
    };
    prop_assert_eq!(outcome_of(decide(request, &o)), Some(Outcome::Retry));
  }

  // [utest->req~tool-merge-pr-retry~1]
  // MergePr.lean の decide_ci_gate_not_finished_spec。
  #[test]
  fn an_unfinished_ci_gate_retries(request in request(), o in any_observations(), unresolved_comments in check_state()) {
    let o = Observations {
      pull_request: Some(PullRequest::Open { head: HEAD }),
      local_head: Some(HEAD),
      required_checks: Some(RequiredChecks { ci_gate: CheckState::NotFinished, unresolved_comments }),
      ..o
    };
    prop_assert_eq!(decide(request, &o), Step::Finish(Reason::CheckNotFinished(RequiredCheck::CiGate)));
  }

  // [utest->req~tool-merge-pr-total~1]
  // MergePr.lean の decide_observe_spec。
  #[test]
  fn asks_only_for_what_is_not_observed(request in request(), o in any_observations()) {
    if let Step::Observe(need) = decide(request, &o) {
      prop_assert!(not_yet_observed(need, &o));
    }
  }

  // [utest->req~tool-merge-pr-total~1]
  // 呼び出しのループは、観測を1つずつ埋めれば、どの答えでも8回以内に終わる。
  #[test]
  fn the_caller_loop_finishes(request in request(), answers in any_observations()) {
    let answers = Observations {
      pull_request: answers.pull_request.or(Some(PullRequest::Open { head: HEAD })),
      local_head: answers.local_head.or(Some(HEAD)),
      required_checks: answers.required_checks.or(passing().required_checks),
      review_threads: answers.review_threads.or(passing().review_threads),
      reevaluation: answers.reevaluation.or(passing().reevaluation),
      activity: answers.activity.or(passing().activity),
      auto_merge: answers.auto_merge.or(Some(AutoMerge::Rejected)),
      plain_merge: answers.plain_merge.or(Some(PlainMerge::Merged)),
    };
    let mut o = Observations::NONE;
    let mut finished = false;
    for _ in 0..=8 {
      match decide(request, &o) {
        | Step::Finish(_) => {
          finished = true;
          break;
        },
        | Step::Observe(need) => record(need, &mut o, &answers),
      }
    }
    prop_assert!(finished);
  }

  // [utest->req~tool-merge-pr-total~1]
  // MergePr.lean の CheckState.of_spec。
  #[test]
  fn check_state_summarises_the_buckets(
    buckets in proptest::collection::vec(prop_oneof![Just(Bucket::Pass), Just(Bucket::Pending), Just(Bucket::Other)], 0..6),
  ) {
    let expected = if buckets.is_empty() || buckets.contains(&Bucket::Pending) {
      CheckState::NotFinished
    } else if buckets.iter().all(|bucket| *bucket == Bucket::Pass) {
      CheckState::Passed
    } else {
      CheckState::Failed
    };
    prop_assert_eq!(CheckState::of(&buckets), expected);
  }
}
