//! Tests of the merge decision. The property tests state the same properties as the Lean proofs in
//! `verification/lean/FraktoryVerification/Tooling/MergePr.lean`, so that a broken decision fails both.

use fraktory_tool_decision::merge_pr::{
  decide, Activity, ActivitySource, AutoMerge, Bucket, CheckState, CommitId, Enqueue, MergeQueue, Need, Observations,
  Outcome, PlainMerge, PullRequest, Reason, Reevaluation, Request, RequiredCheck, RequiredChecks, ReviewThreads,
  RunConclusion, RunRead, RunWait, Step, MAX_REVIEW_THREADS,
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
  prop_oneof![
    Just(PlainMerge::Rejected),
    Just(PlainMerge::Unconfirmed),
    Just(PlainMerge::Merged),
    Just(PlainMerge::Queued)
  ]
}

fn merge_queue() -> impl Strategy<Value = MergeQueue> {
  prop_oneof![
    Just(MergeQueue::Unreadable),
    Just(MergeQueue::NotRequired),
    Just(MergeQueue::Required),
    Just(MergeQueue::Queued)
  ]
}

fn enqueue() -> impl Strategy<Value = Enqueue> {
  prop_oneof![Just(Enqueue::Queued), Just(Enqueue::Rejected), Just(Enqueue::Unconfirmed)]
}

fn run_read() -> impl Strategy<Value = RunRead> {
  let conclusion = prop_oneof![Just(RunConclusion::Success), Just(RunConclusion::Failure), Just(RunConclusion::Other)];
  prop_oneof![
    Just(RunRead::NotFound),
    Just(RunRead::Unreadable),
    Just(RunRead::InProgress),
    (conclusion, any::<bool>())
      .prop_map(|(conclusion, created_at_readable)| RunRead::Completed { conclusion, created_at_readable }),
  ]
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
    (option::of(merge_queue()), option::of(enqueue()), option::of(auto_merge()), option::of(plain_merge())),
  )
    .prop_map(
      |(
        pull_request,
        local_head,
        required_checks,
        review_threads,
        reevaluation,
        activity,
        (merge_queue, enqueue, auto_merge, plain_merge),
      )| {
        Observations {
          pull_request,
          local_head,
          required_checks,
          review_threads,
          reevaluation,
          activity,
          merge_queue,
          enqueue,
          auto_merge,
          plain_merge,
        }
      },
    )
}

/// Observations in which every check before the merge passes, with one field replaced at random, so that the later
/// checks and the merge are reached often.
fn passing_observations() -> impl Strategy<Value = Observations> {
  (observations(), 0..10_usize).prop_map(|(random, keep)| {
    let mut passing = Observations {
      merge_queue: random.merge_queue,
      enqueue: random.enqueue,
      auto_merge: random.auto_merge,
      plain_merge: random.plain_merge,
      ..passing()
    };
    match keep {
      | 0 => passing.pull_request = random.pull_request,
      | 1 => passing.local_head = random.local_head,
      | 2 => passing.required_checks = random.required_checks,
      | 3 => passing.review_threads = random.review_threads,
      | 4 => passing.reevaluation = random.reevaluation,
      | 5 => passing.activity = random.activity,
      | _ => {},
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
    merge_queue: None,
    enqueue: None,
    auto_merge: None,
    plain_merge: None,
  }
}

/// Every check before the merge passes on a base without a merge queue.
const fn passing_without_queue() -> Observations {
  Observations { merge_queue: Some(MergeQueue::NotRequired), ..passing() }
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

/// The commit a merge or the merge queue is pinned to, when the step asks for one.
const fn merge_head(step: Step) -> Option<CommitId> {
  match step {
    | Step::Observe(Need::Enqueue { head } | Need::AutoMerge { head } | Need::PlainMerge { head }) => Some(head),
    | _ => None,
  }
}

/// The step runs `gh pr merge`, which asks for auto-merge on a base with a merge queue.
const fn is_gh_pr_merge(step: Step) -> bool {
  matches!(step, Step::Observe(Need::AutoMerge { .. } | Need::PlainMerge { .. }))
}

/// Every check before the merge passes, it is not `--dry-run`, and the last observation of the merge says that the
/// pull request is in the merge queue: it already was, the request to enter it was confirmed, `--auto` put it there
/// without merging it, or the plain merge after a refused `--auto` put it there.
fn queued_after_every_check(request: Request, o: &Observations) -> bool {
  if request.dry_run || !passes_before_merge(request, o) {
    return false;
  }
  match o.merge_queue {
    | Some(MergeQueue::Queued) => true,
    | Some(MergeQueue::Required) => o.enqueue == Some(Enqueue::Queued),
    | Some(MergeQueue::NotRequired) => match o.auto_merge {
      | Some(AutoMerge::Accepted { merged, in_queue, .. }) => !merged && in_queue,
      | Some(AutoMerge::Rejected) => o.plain_merge == Some(PlainMerge::Queued),
      | None => false,
    },
    | Some(MergeQueue::Unreadable) | None => false,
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
    | Need::MergeQueue => o.merge_queue.is_none(),
    | Need::Enqueue { .. } => o.enqueue.is_none(),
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
    | Need::MergeQueue => o.merge_queue = answers.merge_queue,
    | Need::Enqueue { .. } => o.enqueue = answers.enqueue,
    | Need::AutoMerge { .. } => o.auto_merge = answers.auto_merge,
    | Need::PlainMerge { .. } => o.plain_merge = answers.plain_merge,
  }
}

const NUMBER: Request = Request { dry_run: false, number_given: true };
const BRANCH: Request = Request { dry_run: false, number_given: false };

#[test]
fn reads_in_the_order_of_the_shell_script() {
  let answers = Observations {
    auto_merge: Some(AutoMerge::Rejected),
    plain_merge: Some(PlainMerge::Merged),
    ..passing_without_queue()
  };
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
      Need::MergeQueue,
      Need::AutoMerge { head: HEAD },
      Need::PlainMerge { head: HEAD },
    ]
  );
  assert_eq!(reason, Reason::Merged);
}

#[test]
fn a_base_with_a_merge_queue_enqueues_without_gh_pr_merge() {
  let queue = Observations { merge_queue: Some(MergeQueue::Required), ..passing() };
  assert_eq!(decide(NUMBER, &queue), Step::Observe(Need::Enqueue { head: HEAD }));
  let enqueued = |enqueue| decide(NUMBER, &Observations { enqueue: Some(enqueue), ..queue });
  assert_eq!(enqueued(Enqueue::Queued), Step::Finish(Reason::AddedToMergeQueue));
  assert_eq!(enqueued(Enqueue::Rejected), Step::Finish(Reason::EnqueueRejected));
  assert_eq!(enqueued(Enqueue::Unconfirmed), Step::Finish(Reason::EnqueueUnconfirmed));
  let already = Observations { merge_queue: Some(MergeQueue::Queued), ..passing() };
  assert_eq!(decide(NUMBER, &already), Step::Finish(Reason::AlreadyInMergeQueue));
  let unreadable = Observations { merge_queue: Some(MergeQueue::Unreadable), ..passing() };
  assert_eq!(decide(NUMBER, &unreadable), Step::Finish(Reason::MergeQueueUnreadable));
  assert_eq!(Reason::AlreadyInMergeQueue.outcome(), Outcome::PartialSuccess);
  assert_eq!(Reason::EnqueueRejected.outcome(), Outcome::Fail);
  assert_eq!(Reason::EnqueueUnconfirmed.outcome(), Outcome::Fail);
  assert_eq!(Reason::MergeQueueUnreadable.outcome(), Outcome::Fail);
}

#[test]
fn a_plain_merge_that_enters_the_queue_partially_succeeds() {
  let o = Observations {
    auto_merge: Some(AutoMerge::Rejected),
    plain_merge: Some(PlainMerge::Queued),
    ..passing_without_queue()
  };
  assert_eq!(decide(NUMBER, &o), Step::Finish(Reason::AddedToMergeQueue));
}

#[test]
fn a_run_not_returned_yet_is_read_again_until_the_deadline() {
  assert_eq!(RunWait::after(RunRead::NotFound, 0, 240), RunWait::ReadAgain);
  assert_eq!(RunWait::after(RunRead::NotFound, 239, 240), RunWait::ReadAgain);
  assert_eq!(RunWait::after(RunRead::NotFound, 240, 240), RunWait::Finish(Reevaluation::RunUnreadable));
  assert_eq!(RunWait::after(RunRead::Unreadable, 0, 240), RunWait::Finish(Reevaluation::RunUnreadable));
  assert_eq!(RunWait::after(RunRead::InProgress, 239, 240), RunWait::ReadAgain);
  assert_eq!(RunWait::after(RunRead::InProgress, 240, 240), RunWait::Finish(Reevaluation::TimedOut));
  let completed = RunRead::Completed { conclusion: RunConclusion::Success, created_at_readable: true };
  assert_eq!(
    RunWait::after(completed, 1000, 240),
    RunWait::Finish(Reevaluation::Completed { conclusion: RunConclusion::Success, created_at_readable: true })
  );
}

#[test]
fn a_given_number_skips_the_local_head() {
  let o = Observations { local_head: None, ..passing_without_queue() };
  assert_eq!(decide(NUMBER, &o), Step::Observe(Need::AutoMerge { head: HEAD }));
  assert_eq!(decide(BRANCH, &o), Step::Observe(Need::LocalHead));
}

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
  assert_eq!(decide(NUMBER, &threads(100, 0)), Step::Observe(Need::MergeQueue));
  assert_eq!(decide(NUMBER, &threads(100, 1)), Step::Finish(Reason::UnresolvedReviewThreads));
}

#[test]
fn auto_merge_results() {
  let accepted = |merged, in_queue, auto_merge_enabled| Observations {
    auto_merge: Some(AutoMerge::Accepted { merged, in_queue, auto_merge_enabled }),
    ..passing_without_queue()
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

#[test]
fn check_state_examples() {
  assert_eq!(CheckState::of(&[]), CheckState::NotFinished);
  assert_eq!(CheckState::of(&[Bucket::Pass]), CheckState::Passed);
  assert_eq!(CheckState::of(&[Bucket::Pass, Bucket::Other]), CheckState::Failed);
  assert_eq!(CheckState::of(&[Bucket::Other, Bucket::Pending]), CheckState::NotFinished);
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(4096))]

  // MergePr.lean の decide_success_spec。
  #[test]
  fn success_needs_every_check_and_a_confirmed_merge(request in request(), o in any_observations()) {
    if outcome_of(decide(request, &o)) == Some(Outcome::Success) {
      prop_assert!(passes_before_merge(request, &o));
      prop_assert!(request.dry_run || merge_confirmed(&o));
    }
  }

  // MergePr.lean の decide_merge_spec。
  #[test]
  fn merges_only_after_every_check(request in request(), o in any_observations()) {
    if is_merge(decide(request, &o)) {
      prop_assert!(passes_before_merge(request, &o));
      prop_assert!(!request.dry_run);
    }
  }

  // MergePr.lean の decide_merge_head_spec。マージは、読んだ PR の HEAD に固定する。
  #[test]
  fn a_merge_is_pinned_to_the_head_that_was_read(request in request(), o in any_observations()) {
    if let Some(head) = merge_head(decide(request, &o)) {
      prop_assert_eq!(o.pull_request, Some(PullRequest::Open { head }));
    }
  }

  // MergePr.lean の decide_queued_is_partial_success。マージの前の検査を通り、マージの最後の観測が PR はキューに
  // あると言うなら PARTIAL_SUCCESS。
  #[test]
  fn queued_is_partial_success(request in request(), o in any_observations()) {
    if queued_after_every_check(request, &o) {
      prop_assert_eq!(outcome_of(decide(request, &o)), Some(Outcome::PartialSuccess));
    }
  }

  // MergePr.lean の decide_merge_queue_never_auto_merges。キューのある base では gh pr merge を使わない。
  #[test]
  fn a_merge_queue_never_runs_gh_pr_merge(
    request in request(),
    o in any_observations(),
    merge_queue in prop_oneof![Just(MergeQueue::Required), Just(MergeQueue::Queued)],
  ) {
    let o = Observations { merge_queue: Some(merge_queue), ..o };
    prop_assert!(!is_gh_pr_merge(decide(request, &o)));
  }

  // MergePr.lean の RunWait.after_spec。完了は期限に関係なくその結論で終わり、404 以外で読めなければすぐ終わる。
  // 読み直すのは、404 か終わっていないときの、期限の前だけ。
  #[test]
  fn reads_again_only_before_the_deadline(read in run_read(), elapsed in small_count(), timeout in small_count()) {
    match (RunWait::after(read, elapsed, timeout), read) {
      | (RunWait::Finish(Reevaluation::Completed { conclusion, created_at_readable }), RunRead::Completed { conclusion: c, created_at_readable: r }) => {
        prop_assert_eq!((conclusion, created_at_readable), (c, r));
      },
      | (RunWait::ReadAgain, RunRead::NotFound | RunRead::InProgress) => prop_assert!(elapsed < timeout),
      | (RunWait::Finish(Reevaluation::RunUnreadable), RunRead::Unreadable) => {},
      | (RunWait::Finish(Reevaluation::RunUnreadable), RunRead::NotFound)
      | (RunWait::Finish(Reevaluation::TimedOut), RunRead::InProgress) => prop_assert!(elapsed >= timeout),
      | (wait, read) => prop_assert!(false, "{wait:?} after {read:?}"),
    }
  }

  // MergePr.lean の RunWait.wait_stops。k 番目（0 から）の読み取りが k * poll 秒の後なら、timeout / poll + 2 回以内に
  // 止まる。
  #[test]
  fn the_wait_stops(reads in proptest::collection::vec(run_read(), 0..8), poll in 1..=5_u64, timeout in 0..=12_u64) {
    let bound = timeout / poll + 2;
    let mut stopped = false;
    for k in 0..bound {
      let read = reads.get(usize::try_from(k).unwrap()).copied().unwrap_or(RunRead::InProgress);
      if let RunWait::Finish(_) = RunWait::after(read, k * poll, timeout) {
        stopped = true;
        break;
      }
    }
    prop_assert!(stopped);
  }

  // MergePr.lean の CommitId.same_spec。
  #[test]
  fn same_compares_every_byte(a in commit_id(), b in commit_id()) {
    prop_assert_eq!(a.same(b), a == b);
  }

  // MergePr.lean の decide_unresolved_spec。
  #[test]
  fn an_unresolved_thread_never_merges(request in request(), o in any_observations(), unresolved in 1..=u64::MAX) {
    let total = o.review_threads.map_or(0, |threads| threads.total);
    let o = Observations { review_threads: Some(ReviewThreads { total, unresolved }), ..o };
    let step = decide(request, &o);
    prop_assert!(!is_merge(step));
    prop_assert!(!matches!(outcome_of(step), Some(Outcome::Success | Outcome::PartialSuccess)));
  }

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

  // MergePr.lean の decide_observe_spec。
  #[test]
  fn asks_only_for_what_is_not_observed(request in request(), o in any_observations()) {
    if let Step::Observe(need) = decide(request, &o) {
      prop_assert!(not_yet_observed(need, &o));
    }
  }

  // 呼び出しのループは、観測を1つずつ埋めれば、どの答えでも10回以内に終わる。
  #[test]
  fn the_caller_loop_finishes(request in request(), answers in any_observations()) {
    let answers = Observations {
      pull_request: answers.pull_request.or(Some(PullRequest::Open { head: HEAD })),
      local_head: answers.local_head.or(Some(HEAD)),
      required_checks: answers.required_checks.or(passing().required_checks),
      review_threads: answers.review_threads.or(passing().review_threads),
      reevaluation: answers.reevaluation.or(passing().reevaluation),
      activity: answers.activity.or(passing().activity),
      merge_queue: answers.merge_queue.or(Some(MergeQueue::NotRequired)),
      enqueue: answers.enqueue.or(Some(Enqueue::Queued)),
      auto_merge: answers.auto_merge.or(Some(AutoMerge::Rejected)),
      plain_merge: answers.plain_merge.or(Some(PlainMerge::Merged)),
    };
    let mut o = Observations::NONE;
    let mut finished = false;
    for _ in 0..=10 {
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
