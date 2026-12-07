//! Checks the rules of the reference model `models/tooling/merge_pr.qnt` against the merge decision.
//!
//! - The path of the decision from the observed answers: `decide`, `Reason::outcome`
//! - Whether to read the re-evaluation run again: `RunWait::after`

use fraktory_tool_decision::merge_pr::{
  decide, Activity, ActivitySource, AutoMerge, CheckState, CommitId, Enqueue, MergeQueue, Need, Observations, Outcome,
  PlainMerge, PullRequest, Reason, Reevaluation, Request, RequiredCheck, RequiredChecks, ReviewThreads, RunConclusion,
  RunRead, RunWait, Step,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

/// The model state that the driver reproduces. The field order is the order in which mutate-model picks "the first
/// field that differs". The model also holds the answers and the reads it picked (`answers`, `wait_reads`,
/// `wait_poll`, `wait_timeout`, `wait_last_elapsed`) for its invariants; they are not compared.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct MergePrState {
  needs: Vec<String>,
  pinned_head: String,
  reason: String,
  outcome: String,
  wait_result: String,
  wait_count: i64,
}

#[derive(Default)]
struct MergePrDriver {
  needs: Vec<String>,
  pinned_head: String,
  reason: String,
  outcome: String,
  wait_result: String,
  wait_count: i64,
}

impl State<MergePrDriver> for MergePrState {
  fn from_driver(driver: &MergePrDriver) -> Result<Self> {
    Ok(Self {
      needs: driver.needs.clone(),
      pinned_head: driver.pinned_head.clone(),
      reason: driver.reason.clone(),
      outcome: driver.outcome.clone(),
      wait_result: driver.wait_result.clone(),
      wait_count: driver.wait_count,
    })
  }
}

/// The answers that the model picked for one merge, spelled as the model spells them.
struct Picked {
  pull_request: String,
  pr_head: String,
  local_head: String,
  ci_gate: String,
  unresolved_comments: String,
  threads_total: i64,
  threads_unresolved: i64,
  reevaluation: String,
  conclusion: String,
  created_at_readable: bool,
  activity: String,
  activity_count: i64,
  merge_queue: String,
  enqueue: String,
  auto_merge: String,
  auto_merged: bool,
  auto_in_queue: bool,
  auto_enabled: bool,
  plain_merge: String,
}

// mutate-model の照合器は、エラーの文の目印 `driver parse failed: action=<action>` で、driver の変換の失敗（項目 parse）と
// action を見分ける。
fn unknown(action: &str, what: &str, text: &str) -> anyhow::Error {
  anyhow::anyhow!("driver parse failed: action={action} unknown {what} {text:?}")
}

/// The two commits of the model differ only in the last byte, so that a comparison of the first bytes is not enough.
fn commit(text: &str) -> Result<CommitId> {
  let mut id = CommitId([0xaa; 20]);
  match text {
    | "a" => {},
    | "b" => id.0[19] = 0xab,
    | other => return Err(unknown("runMerge", "commit", other)),
  }
  Ok(id)
}

fn commit_name(id: CommitId) -> Result<String> {
  for name in ["a", "b"] {
    if commit(name)? == id {
      return Ok(name.to_owned());
    }
  }
  Err(anyhow::anyhow!("decide pinned a commit that was not read: {id:?}"))
}

fn check_state(text: &str) -> Result<CheckState> {
  Ok(match text {
    | "NotFinished" => CheckState::NotFinished,
    | "Failed" => CheckState::Failed,
    | "Passed" => CheckState::Passed,
    | other => return Err(unknown("runMerge", "check state", other)),
  })
}

fn conclusion(text: &str) -> Result<RunConclusion> {
  Ok(match text {
    | "Success" => RunConclusion::Success,
    | "Failure" => RunConclusion::Failure,
    | "Other" => RunConclusion::Other,
    | other => return Err(unknown("runMerge", "conclusion", other)),
  })
}

/// The observations that answer every need of the decision.
fn answers(p: &Picked) -> Result<Observations> {
  let head = commit(&p.pr_head)?;
  Ok(Observations {
    pull_request: Some(match p.pull_request.as_str() {
      | "Unreadable" => PullRequest::Unreadable,
      | "NotOpen" => PullRequest::NotOpen,
      | "Open" => PullRequest::Open { head },
      | other => return Err(unknown("runMerge", "pull request", other)),
    }),
    local_head: Some(commit(&p.local_head)?),
    required_checks: Some(RequiredChecks {
      ci_gate: check_state(&p.ci_gate)?,
      unresolved_comments: check_state(&p.unresolved_comments)?,
    }),
    review_threads: Some(ReviewThreads {
      total: u64::try_from(p.threads_total)?,
      unresolved: u64::try_from(p.threads_unresolved)?,
    }),
    reevaluation: Some(match p.reevaluation.as_str() {
      | "DispatchFailed" => Reevaluation::DispatchFailed,
      | "RunUnidentified" => Reevaluation::RunUnidentified,
      | "RunUnreadable" => Reevaluation::RunUnreadable,
      | "TimedOut" => Reevaluation::TimedOut,
      | "Completed" => {
        Reevaluation::Completed { conclusion: conclusion(&p.conclusion)?, created_at_readable: p.created_at_readable }
      },
      | other => return Err(unknown("runMerge", "reevaluation", other)),
    }),
    activity: Some(match p.activity.as_str() {
      | "IssueComments" => Activity::Unreadable(ActivitySource::IssueComments),
      | "ReviewComments" => Activity::Unreadable(ActivitySource::ReviewComments),
      | "Reviews" => Activity::Unreadable(ActivitySource::Reviews),
      | "Count" => Activity::Count(u64::try_from(p.activity_count)?),
      | other => return Err(unknown("runMerge", "activity", other)),
    }),
    merge_queue: Some(match p.merge_queue.as_str() {
      | "Unreadable" => MergeQueue::Unreadable,
      | "NotRequired" => MergeQueue::NotRequired,
      | "Required" => MergeQueue::Required,
      | "Queued" => MergeQueue::Queued,
      | other => return Err(unknown("runMerge", "merge queue", other)),
    }),
    enqueue: Some(match p.enqueue.as_str() {
      | "Queued" => Enqueue::Queued,
      | "Rejected" => Enqueue::Rejected,
      | "Unconfirmed" => Enqueue::Unconfirmed,
      | other => return Err(unknown("runMerge", "enqueue", other)),
    }),
    auto_merge: Some(match p.auto_merge.as_str() {
      | "Rejected" => AutoMerge::Rejected,
      | "Accepted" => {
        AutoMerge::Accepted { merged: p.auto_merged, in_queue: p.auto_in_queue, auto_merge_enabled: p.auto_enabled }
      },
      | other => return Err(unknown("runMerge", "auto merge", other)),
    }),
    plain_merge: Some(match p.plain_merge.as_str() {
      | "Rejected" => PlainMerge::Rejected,
      | "Unconfirmed" => PlainMerge::Unconfirmed,
      | "Merged" => PlainMerge::Merged,
      | "Queued" => PlainMerge::Queued,
      | other => return Err(unknown("runMerge", "plain merge", other)),
    }),
  })
}

const fn need_name(need: Need) -> &'static str {
  match need {
    | Need::PullRequest => "PullRequest",
    | Need::LocalHead => "LocalHead",
    | Need::RequiredChecks => "RequiredChecks",
    | Need::ReviewThreads => "ReviewThreads",
    | Need::Reevaluation => "Reevaluation",
    | Need::ActivityAfterReevaluation => "ActivityAfterReevaluation",
    | Need::MergeQueue => "MergeQueue",
    | Need::Enqueue { .. } => "Enqueue",
    | Need::AutoMerge { .. } => "AutoMerge",
    | Need::PlainMerge { .. } => "PlainMerge",
  }
}

const fn check_name(check: RequiredCheck) -> &'static str {
  match check {
    | RequiredCheck::CiGate => "CiGate",
    | RequiredCheck::UnresolvedComments => "UnresolvedComments",
  }
}

const fn source_name(source: ActivitySource) -> &'static str {
  match source {
    | ActivitySource::IssueComments => "IssueComments",
    | ActivitySource::ReviewComments => "ReviewComments",
    | ActivitySource::Reviews => "Reviews",
  }
}

fn reason_name(reason: Reason) -> String {
  let name = match reason {
    | Reason::CheckNotFinished(check) => return format!("CheckNotFinished({})", check_name(check)),
    | Reason::CheckFailed(check) => return format!("CheckFailed({})", check_name(check)),
    | Reason::ActivityUnreadable(source) => return format!("ActivityUnreadable({})", source_name(source)),
    | Reason::PullRequestUnreadable => "PullRequestUnreadable",
    | Reason::PullRequestNotOpen => "PullRequestNotOpen",
    | Reason::HeadMismatch => "HeadMismatch",
    | Reason::TooManyReviewThreads => "TooManyReviewThreads",
    | Reason::UnresolvedReviewThreads => "UnresolvedReviewThreads",
    | Reason::ReevaluationNotDispatched => "ReevaluationNotDispatched",
    | Reason::ReevaluationRunUnidentified => "ReevaluationRunUnidentified",
    | Reason::ReevaluationRunUnreadable => "ReevaluationRunUnreadable",
    | Reason::ReevaluationTimedOut => "ReevaluationTimedOut",
    | Reason::ReevaluationFailed => "ReevaluationFailed",
    | Reason::ReevaluationNotSuccessful => "ReevaluationNotSuccessful",
    | Reason::ReevaluationCreatedAtUnreadable => "ReevaluationCreatedAtUnreadable",
    | Reason::ActivityAfterReevaluation => "ActivityAfterReevaluation",
    | Reason::DryRunPassed => "DryRunPassed",
    | Reason::MergeQueueUnreadable => "MergeQueueUnreadable",
    | Reason::AlreadyInMergeQueue => "AlreadyInMergeQueue",
    | Reason::EnqueueRejected => "EnqueueRejected",
    | Reason::EnqueueUnconfirmed => "EnqueueUnconfirmed",
    | Reason::MergedByAutoMerge => "MergedByAutoMerge",
    | Reason::AddedToMergeQueue => "AddedToMergeQueue",
    | Reason::AutoMergeEnabled => "AutoMergeEnabled",
    | Reason::AutoMergeUnconfirmed => "AutoMergeUnconfirmed",
    | Reason::MergeRejected => "MergeRejected",
    | Reason::MergeUnconfirmed => "MergeUnconfirmed",
    | Reason::Merged => "Merged",
  };
  name.to_owned()
}

const fn outcome_word(outcome: Outcome) -> &'static str {
  match outcome {
    | Outcome::Success => "SUCCESS",
    | Outcome::PartialSuccess => "PARTIAL_SUCCESS",
    | Outcome::Retry => "RETRY",
    | Outcome::Fail => "FAIL",
  }
}

fn run_read(text: &str) -> Result<RunRead> {
  Ok(match text {
    | "NotFound" => RunRead::NotFound,
    | "Unreadable" => RunRead::Unreadable,
    | "InProgress" => RunRead::InProgress,
    | "Completed" => RunRead::Completed { conclusion: RunConclusion::Success, created_at_readable: true },
    | other => return Err(unknown("waitRun", "run read", other)),
  })
}

const fn wait_result_name(reevaluation: Reevaluation) -> &'static str {
  match reevaluation {
    | Reevaluation::Completed { .. } => "Completed",
    | Reevaluation::RunUnreadable => "RunUnreadable",
    | Reevaluation::TimedOut => "TimedOut",
    | Reevaluation::DispatchFailed => "DispatchFailed",
    | Reevaluation::RunUnidentified => "RunUnidentified",
  }
}

impl MergePrDriver {
  /// Runs [`decide`] to its end, answering each need from the picked answers, as the xtask answers it from GitHub.
  fn run_merge(&mut self, request: Request, picked: &Picked) -> Result {
    let answers = answers(picked)?;
    let mut observations = Observations::NONE;
    self.needs.clear();
    self.pinned_head.clear();
    // 観測の項目は10個なので、それより多く求められたら判断が止まっていない。
    for _ in 0..16 {
      match decide(request, &observations) {
        | Step::Finish(reason) => {
          self.reason = reason_name(reason);
          self.outcome = outcome_word(reason.outcome()).to_owned();
          return Ok(());
        },
        | Step::Observe(need) => {
          self.needs.push(need_name(need).to_owned());
          match need {
            | Need::PullRequest => observations.pull_request = answers.pull_request,
            | Need::LocalHead => observations.local_head = answers.local_head,
            | Need::RequiredChecks => observations.required_checks = answers.required_checks,
            | Need::ReviewThreads => observations.review_threads = answers.review_threads,
            | Need::Reevaluation => observations.reevaluation = answers.reevaluation,
            | Need::ActivityAfterReevaluation => observations.activity = answers.activity,
            | Need::MergeQueue => observations.merge_queue = answers.merge_queue,
            | Need::Enqueue { head } => {
              self.pinned_head = commit_name(head)?;
              observations.enqueue = answers.enqueue;
            },
            | Need::AutoMerge { head } => {
              self.pinned_head = commit_name(head)?;
              observations.auto_merge = answers.auto_merge;
            },
            | Need::PlainMerge { head } => {
              self.pinned_head = commit_name(head)?;
              observations.plain_merge = answers.plain_merge;
            },
          }
        },
      }
    }
    Err(anyhow::anyhow!("decide did not finish: {:?}", self.needs))
  }

  /// Reads the run as the xtask does: the k-th read (from 0) is `k * poll` seconds after the dispatch.
  fn wait_run(&mut self, reads: &[String], poll: i64, timeout: i64) -> Result {
    let poll = u64::try_from(poll)?;
    let timeout = u64::try_from(timeout)?;
    self.wait_result = "ReadAgain".to_owned();
    self.wait_count = 0;
    for (k, read) in (0_u64..).zip(reads) {
      self.wait_count += 1;
      match RunWait::after(run_read(read)?, k * poll, timeout) {
        | RunWait::ReadAgain => {},
        | RunWait::Finish(reevaluation) => {
          wait_result_name(reevaluation).clone_into(&mut self.wait_result);
          return Ok(());
        },
      }
    }
    Ok(())
  }
}

impl Driver for MergePrDriver {
  type State = MergePrState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self::default(),
      runMerge(
        passing: bool,
        dry_run: bool,
        number_given: bool,
        pull_request: String,
        pr_head: String,
        local_head: String,
        ci_gate: String,
        unresolved_comments: String,
        threads_total: i64,
        threads_unresolved: i64,
        reevaluation: String,
        conclusion: String,
        created_at_readable: bool,
        activity: String,
        activity_count: i64,
        merge_queue: String,
        enqueue: String,
        auto_merge: String,
        auto_merged: bool,
        auto_in_queue: bool,
        auto_enabled: bool,
        plain_merge: String
      ) => {
        let picked = Picked {
          pull_request,
          pr_head,
          local_head,
          ci_gate,
          unresolved_comments,
          threads_total,
          threads_unresolved,
          reevaluation,
          conclusion,
          created_at_readable,
          activity,
          activity_count,
          merge_queue,
          enqueue,
          auto_merge,
          auto_merged,
          auto_in_queue,
          auto_enabled,
          plain_merge,
        };
        // passing は答えを選ぶ集合を絞るだけで、選んだ答えはほかの引数にある。
        let _ = passing;
        self.run_merge(Request { dry_run, number_given }, &picked)?;
      },
      waitRun(r0: String, r1: String, r2: String, r3: String, r4: String, poll: i64, timeout: i64) => {
        self.wait_run(&[r0, r1, r2, r3, r4], poll, timeout)?;
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/merge_pr.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn merge_pr_matches_model() -> impl Driver {
  MergePrDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/merge_pr.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn merge_pr_matches_model_with_random_seed() -> impl Driver {
  MergePrDriver::default()
}
