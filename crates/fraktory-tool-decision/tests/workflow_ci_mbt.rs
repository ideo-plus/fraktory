//! Model-based tests for `models/tooling/workflow_ci.qnt` (CI checkout verification, Lean change detection,
//! and Wave 6 CI concurrency, syn-check guard, and time-margin decisions).

use fraktory_tool_decision::workflow::{
  ci_check::{self, ConcurrencyGroupKind, PushMainQueueState, SynCheckBasePlan, SynCheckGuardVerdict},
  lean_changes::{self, any_relevant, BaseSource, Need, Observations, Reason, Step},
  merge_group_first_parent, merge_group_head, pull_request_base, test_merge, PullRequestBase,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct WorkflowCiState {
  checkout_written_base: String,
  test_merge_ok: bool,
  group_head_ok: bool,
  group_first_parent_ok: bool,
  lean_source: String,
  lean_relevant: bool,
  lean_run: bool,
  lean_reason: String,
  ci_main_pr_group: String,
  ci_main_pr_cancel: bool,
  ci_group: String,
  ci_cancel: bool,
  ci_queue_running_after: i64,
  ci_queue_pending_after: i64,
  ci_queue_replaced: i64,
  ci_syn_base_plan: String,
  ci_syn_verdict: String,
  ci_syn_passes: bool,
  ci_exceeds_margin: bool,
}

#[derive(Default)]
struct WorkflowCiDriver {
  checkout_written_base: String,
  test_merge_ok: bool,
  group_head_ok: bool,
  group_first_parent_ok: bool,
  lean_source: String,
  lean_relevant: bool,
  lean_run: bool,
  lean_reason: String,
  ci_main_pr_group: String,
  ci_main_pr_cancel: bool,
  ci_group: String,
  ci_cancel: bool,
  ci_queue_running_after: i64,
  ci_queue_pending_after: i64,
  ci_queue_replaced: i64,
  ci_syn_base_plan: String,
  ci_syn_verdict: String,
  ci_syn_passes: bool,
  ci_exceeds_margin: bool,
}

impl State<WorkflowCiDriver> for WorkflowCiState {
  fn from_driver(driver: &WorkflowCiDriver) -> Result<Self> {
    Ok(Self {
      checkout_written_base: driver.checkout_written_base.clone(),
      test_merge_ok: driver.test_merge_ok,
      group_head_ok: driver.group_head_ok,
      group_first_parent_ok: driver.group_first_parent_ok,
      lean_source: driver.lean_source.clone(),
      lean_relevant: driver.lean_relevant,
      lean_run: driver.lean_run,
      lean_reason: driver.lean_reason.clone(),
      ci_main_pr_group: driver.ci_main_pr_group.clone(),
      ci_main_pr_cancel: driver.ci_main_pr_cancel,
      ci_group: driver.ci_group.clone(),
      ci_cancel: driver.ci_cancel,
      ci_queue_running_after: driver.ci_queue_running_after,
      ci_queue_pending_after: driver.ci_queue_pending_after,
      ci_queue_replaced: driver.ci_queue_replaced,
      ci_syn_base_plan: driver.ci_syn_base_plan.clone(),
      ci_syn_verdict: driver.ci_syn_verdict.clone(),
      ci_syn_passes: driver.ci_syn_passes,
      ci_exceeds_margin: driver.ci_exceeds_margin,
    })
  }
}

const fn source_name(source: BaseSource) -> &'static str {
  match source {
    | BaseSource::PullRequest => "PullRequest",
    | BaseSource::MergeGroup => "MergeGroup",
    | BaseSource::Push => "Push",
    | BaseSource::None => "None",
  }
}

const fn reason_name(reason: Reason) -> &'static str {
  match reason {
    | Reason::NoBase => "NoBase",
    | Reason::Changed => "Changed",
    | Reason::Unchanged => "Unchanged",
  }
}

const fn concurrency_group_name(group: ConcurrencyGroupKind) -> &'static str {
  match group {
    | ConcurrencyGroupKind::MainPrCiMergeGroup => "MainPrCiMergeGroup",
    | ConcurrencyGroupKind::MainPrCiPullRequest => "MainPrCiPullRequest",
    | ConcurrencyGroupKind::MainPrCiIsolatedRun => "MainPrCiIsolatedRun",
    | ConcurrencyGroupKind::CiPushMain => "CiPushMain",
    | ConcurrencyGroupKind::CiPullRequest => "CiPullRequest",
    | ConcurrencyGroupKind::CiIsolatedRun => "CiIsolatedRun",
  }
}

const fn syn_check_plan_name(plan: SynCheckBasePlan) -> &'static str {
  match plan {
    | SynCheckBasePlan::ComparePullRequest => "ComparePullRequest",
    | SynCheckBasePlan::CompareMergeGroup => "CompareMergeGroup",
    | SynCheckBasePlan::ComparePushBefore => "ComparePushBefore",
    | SynCheckBasePlan::CompareDispatchBase => "CompareDispatchBase",
    | SynCheckBasePlan::SkipBaseDiff => "SkipBaseDiff",
    | SynCheckBasePlan::MissingBase => "MissingBase",
  }
}

const fn syn_check_verdict_name(verdict: SynCheckGuardVerdict) -> &'static str {
  match verdict {
    | SynCheckGuardVerdict::Pass => "Pass",
    | SynCheckGuardVerdict::PassSkippedBase => "PassSkippedBase",
    | SynCheckGuardVerdict::SuppressionForbidden => "SuppressionForbidden",
    | SynCheckGuardVerdict::HeadViolations => "HeadViolations",
    | SynCheckGuardVerdict::MissingBase => "MissingBase",
    | SynCheckGuardVerdict::MissingBaseCommit => "MissingBaseCommit",
    | SynCheckGuardVerdict::MissingBaseScript => "MissingBaseScript",
    | SynCheckGuardVerdict::BaseRuleViolations => "BaseRuleViolations",
  }
}

impl WorkflowCiDriver {
  #[allow(clippy::too_many_arguments)]
  fn check_checkout(
    &mut self,
    header: &[String],
    first_parents: &[String],
    main_first_parents: &[String],
    base: &str,
    head: &str,
    actual_base: &str,
    commit: &str,
    base_ref: &str,
  ) {
    let header = header.join("\n");
    let first_parents = first_parents.join("\n");
    let main_first_parents = main_first_parents.join("\n");
    self.test_merge_ok = test_merge(
      header.as_bytes(),
      base.as_bytes(),
      head.as_bytes(),
      actual_base.as_bytes(),
      first_parents.as_bytes(),
      main_first_parents.as_bytes(),
    );
    // What ci-checkout pull-request writes to `base`: nothing when the test merge into main fails.
    self.checkout_written_base = match pull_request_base(base_ref.as_bytes()) {
      | PullRequestBase::EventBase => base.to_owned(),
      | PullRequestBase::TestMergeFirstParent if self.test_merge_ok => actual_base.to_owned(),
      | PullRequestBase::TestMergeFirstParent => String::new(),
    };
    self.group_head_ok = merge_group_head(commit.as_bytes(), head.as_bytes());
    self.group_first_parent_ok =
      merge_group_first_parent(commit.as_bytes(), base.as_bytes(), head.as_bytes(), first_parents.as_bytes());
  }

  fn decide_lean(&mut self, event: &str, base: &str, base_is_commit: bool, changed: &[String]) -> Result {
    let source = BaseSource::of(event.as_bytes());
    let chosen = if source == BaseSource::None { "" } else { base };
    let listing: Vec<u8> = changed.iter().flat_map(|path| path.bytes().chain([0])).collect();
    self.lean_source = source_name(source).to_owned();
    self.lean_relevant = any_relevant(&listing);
    let mut observations = Observations::NONE;
    for _ in 0..4 {
      match lean_changes::decide(chosen.as_bytes(), &observations) {
        | Step::Finish(reason) => {
          self.lean_run = reason.runs();
          self.lean_reason = reason_name(reason).to_owned();
          return Ok(());
        },
        | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(base_is_commit),
        | Step::Observe(Need::RelevantChange) => observations.relevant_change = Some(self.lean_relevant),
      }
    }
    Err(anyhow::anyhow!("decide did not finish for {event:?} {base:?}"))
  }

  #[allow(clippy::too_many_arguments)]
  fn decide_ci_check(
    &mut self,
    workflow_is_ci: bool,
    event: &str,
    ref_is_main: bool,
    event_action: &str,
    attempt: i64,
    running_before: i64,
    pending_before: i64,
    incoming: i64,
    has_suppression: bool,
    base_named: bool,
    base_commit_exists: bool,
    base_script_exists: bool,
    base_violations: i64,
    head_violations: i64,
    elapsed: i64,
    timeout_mins: i64,
  ) -> Result {
    let attempt = u32::try_from(attempt)?;
    let main_pr = ci_check::decide_main_pr_ci_concurrency(event.as_bytes(), event_action.as_bytes(), attempt);
    let ci =
      ci_check::decide_ci_concurrency(workflow_is_ci, event.as_bytes(), ref_is_main, event_action.as_bytes(), attempt);
    let queue_before = PushMainQueueState::new(
      (running_before > 0).then(|| u32::try_from(running_before).expect("non-negative")),
      (pending_before > 0).then(|| u32::try_from(pending_before).expect("non-negative")),
      0,
    );
    let queue_after = ci_check::enqueue_push_main(queue_before, u32::try_from(incoming)?);
    let base_sha: &[u8] = if base_named { b"20ceb35c3a1f1b0e7bd0d3e8d1c5f9a7b6e4d2c1" } else { b"" };
    let plan = ci_check::decide_syn_check_base(event.as_bytes(), base_sha, base_sha, base_sha, base_sha);
    let verdict = ci_check::decide_syn_check_guard(
      has_suppression,
      plan,
      base_commit_exists,
      base_script_exists,
      u32::try_from(base_violations)?,
      u32::try_from(head_violations)?,
    );
    self.ci_main_pr_group = concurrency_group_name(main_pr.group).to_owned();
    self.ci_main_pr_cancel = main_pr.cancel_in_progress;
    self.ci_group = concurrency_group_name(ci.group).to_owned();
    self.ci_cancel = ci.cancel_in_progress;
    self.ci_queue_running_after = i64::from(queue_after.running.unwrap_or(0));
    self.ci_queue_pending_after = i64::from(queue_after.pending.unwrap_or(0));
    self.ci_queue_replaced = i64::from(queue_after.replaced_count);
    self.ci_syn_base_plan = syn_check_plan_name(plan).to_owned();
    self.ci_syn_verdict = syn_check_verdict_name(verdict).to_owned();
    self.ci_syn_passes = verdict.passes();
    self.ci_exceeds_margin = ci_check::exceeds_time_margin(u64::try_from(elapsed)?, u64::try_from(timeout_mins)?);
    Ok(())
  }
}

impl Driver for WorkflowCiDriver {
  type State = WorkflowCiState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self {
        lean_source: "None".to_owned(),
        lean_run: true,
        ..Self::default()
      },
      checkCheckout(
        header: Vec<String>,
        first_parents: Vec<String>,
        main_first_parents: Vec<String>,
        base: String,
        head_sha: String,
        actual_base: String,
        commit: String,
        base_ref: String
      ) => {
        self.check_checkout(
          &header,
          &first_parents,
          &main_first_parents,
          &base,
          &head_sha,
          &actual_base,
          &commit,
          &base_ref,
        );
      },
      checkTestMerge(
        header: Vec<String>,
        first_parents: Vec<String>,
        main_first_parents: Vec<String>,
        base: String,
        head_sha: String,
        actual_base: String,
        commit: String,
        base_ref: String
      ) => {
        self.check_checkout(
          &header,
          &first_parents,
          &main_first_parents,
          &base,
          &head_sha,
          &actual_base,
          &commit,
          &base_ref,
        );
      },
      decideLean(event: String, base: String, base_is_commit: bool, changed: Vec<String>) => {
        self.decide_lean(&event, &base, base_is_commit, &changed)?;
      },
      decideCiCheck(
        workflow_is_ci: bool,
        event: String,
        ref_is_main: bool,
        event_action: String,
        attempt: i64,
        running_before: i64,
        pending_before: i64,
        incoming: i64,
        has_suppression: bool,
        base_named: bool,
        base_commit_exists: bool,
        base_script_exists: bool,
        base_violations: i64,
        head_violations: i64,
        elapsed: i64,
        timeout_mins: i64
      ) => {
        self.decide_ci_check(
          workflow_is_ci,
          &event,
          ref_is_main,
          &event_action,
          attempt,
          running_before,
          pending_before,
          incoming,
          has_suppression,
          base_named,
          base_commit_exists,
          base_script_exists,
          base_violations,
          head_violations,
          elapsed,
          timeout_mins,
        )?;
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/workflow_ci.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn workflow_ci_matches_model() -> impl Driver {
  WorkflowCiDriver::default()
}

#[quint_run(spec = "../../models/tooling/workflow_ci.qnt", max_samples = 200, max_steps = 16)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn workflow_ci_matches_model_with_random_seed() -> impl Driver {
  WorkflowCiDriver::default()
}
