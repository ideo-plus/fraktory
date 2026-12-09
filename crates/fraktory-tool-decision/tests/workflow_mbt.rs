//! Checks the rules of the reference model `models/tooling/workflow.qnt` against the decisions of the workflows.
//!
//! - Whether an event makes a run and a job: `trigger::subscribed`, `trigger::evaluate`, `trigger::decide`
//! - Whether the checkout of CI is the commit that the event names: `test_merge`, `merge_group_head`
//! - Whether CI runs the Lean checks: `lean_changes::BaseSource::of`, `lean_changes::decide`, `any_relevant`
//! - Whether `Fraktory CI Gate` passes: `all_succeeded`
//! - The pull request of a merge group and the state of `Check unresolved comments`: `queue_pr_number`, `succeeded`
//!
//! The model also sends events to its own copy of Review Thread Resolution (`fireReviewThreadResolution`). The driver
//! does not compare it: `cargo xtask workflow-triggers` checks the same rules on the real workflow for every
//! combination of the events.

use fraktory_tool_decision::workflow::{
  all_succeeded,
  ci_check::{
    self, CiJob, ConcurrencyGroupKind, DispatchJobFilter, PushMainQueueState, SynCheckBasePlan, SynCheckGuardVerdict,
  },
  ignored_tests::{self, AuditVerdict, EntryInput, EntryVerdict, IssueState},
  lean_changes::{self, any_relevant, BaseSource, Need, Observations, Reason, Step},
  merge_group_first_parent, merge_group_head, queue_pr_number,
  requirements_trace_daily::{self, DailyInput, IssueAction},
  succeeded,
  sweep::{self, BranchStatus, Decision, RunMeta},
  test_merge,
  trigger::{decide, evaluate, subscribed, Node, Outcome, Value},
  veil_changes::{self, VeilBaseSource},
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

/// A value of the model (`Val`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
struct Val {
  kind: Kind,
  id: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
  Undefined,
  Null,
  Bool,
  Number,
  Text,
  Object,
}

/// A node of the model (`Node`).
#[derive(Debug, Clone, Deserialize)]
struct ModelNode {
  op: String,
  leaf: Val,
  left: i64,
  right: i64,
}

/// A list of names of the model (`NameList`).
#[derive(Debug, Clone, Deserialize)]
struct NameList {
  listed: bool,
  names: Vec<i64>,
}

/// A name of the model (`Name`).
#[derive(Debug, Clone, Copy, Deserialize)]
struct Name {
  present: bool,
  id: i64,
}

/// The model state that the driver reproduces. The model also holds the inputs of the last decisions
/// (`trigger_nodes`, `checkout_parents`, `lean_event`, ...) for its invariants, and the outcomes of its copy of Review
/// Thread Resolution; they are not compared.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct WorkflowState {
  trigger_subscribed: bool,
  trigger_values: Vec<Val>,
  trigger_outcome: String,
  test_merge_ok: bool,
  group_head_ok: bool,
  group_first_parent_ok: bool,
  lean_source: String,
  lean_relevant: bool,
  lean_run: bool,
  lean_reason: String,
  veil_source: String,
  veil_relevant: bool,
  veil_run: bool,
  veil_reason: String,
  gate_passes: bool,
  queue_number: String,
  status_success: bool,
  sweep_decision: String,
  ignored_entry_verdict: String,
  ignored_audit_verdict: String,
  daily_managed_issue: bool,
  daily_action: String,
  daily_mutates_issue: bool,
  daily_exits_cleanly: bool,
  ci_main_pr_group: String,
  ci_main_pr_cancel: bool,
  ci_group: String,
  ci_cancel: bool,
  ci_queue_running_after: i64,
  ci_queue_pending_after: i64,
  ci_queue_replaced: i64,
  ci_job_runs: bool,
  ci_syn_base_plan: String,
  ci_syn_verdict: String,
  ci_syn_passes: bool,
  ci_exceeds_margin: bool,
}

#[derive(Default)]
struct WorkflowDriver {
  trigger_subscribed: bool,
  trigger_values: Vec<Val>,
  trigger_outcome: String,
  test_merge_ok: bool,
  group_head_ok: bool,
  group_first_parent_ok: bool,
  lean_source: String,
  lean_relevant: bool,
  lean_run: bool,
  lean_reason: String,
  veil_source: String,
  veil_relevant: bool,
  veil_run: bool,
  veil_reason: String,
  gate_passes: bool,
  queue_number: String,
  status_success: bool,
  sweep_decision: String,
  ignored_entry_verdict: String,
  ignored_audit_verdict: String,
  daily_managed_issue: bool,
  daily_action: String,
  daily_mutates_issue: bool,
  daily_exits_cleanly: bool,
  ci_main_pr_group: String,
  ci_main_pr_cancel: bool,
  ci_group: String,
  ci_cancel: bool,
  ci_queue_running_after: i64,
  ci_queue_pending_after: i64,
  ci_queue_replaced: i64,
  ci_job_runs: bool,
  ci_syn_base_plan: String,
  ci_syn_verdict: String,
  ci_syn_passes: bool,
  ci_exceeds_margin: bool,
}

impl State<WorkflowDriver> for WorkflowState {
  fn from_driver(driver: &WorkflowDriver) -> Result<Self> {
    Ok(Self {
      trigger_subscribed: driver.trigger_subscribed,
      trigger_values: driver.trigger_values.clone(),
      trigger_outcome: driver.trigger_outcome.clone(),
      test_merge_ok: driver.test_merge_ok,
      group_head_ok: driver.group_head_ok,
      group_first_parent_ok: driver.group_first_parent_ok,
      lean_source: driver.lean_source.clone(),
      lean_relevant: driver.lean_relevant,
      lean_run: driver.lean_run,
      lean_reason: driver.lean_reason.clone(),
      veil_source: driver.veil_source.clone(),
      veil_relevant: driver.veil_relevant,
      veil_run: driver.veil_run,
      veil_reason: driver.veil_reason.clone(),
      gate_passes: driver.gate_passes,
      queue_number: driver.queue_number.clone(),
      status_success: driver.status_success,
      sweep_decision: driver.sweep_decision.clone(),
      ignored_entry_verdict: driver.ignored_entry_verdict.clone(),
      ignored_audit_verdict: driver.ignored_audit_verdict.clone(),
      daily_managed_issue: driver.daily_managed_issue,
      daily_action: driver.daily_action.clone(),
      daily_mutates_issue: driver.daily_mutates_issue,
      daily_exits_cleanly: driver.daily_exits_cleanly,
      ci_main_pr_group: driver.ci_main_pr_group.clone(),
      ci_main_pr_cancel: driver.ci_main_pr_cancel,
      ci_group: driver.ci_group.clone(),
      ci_cancel: driver.ci_cancel,
      ci_queue_running_after: driver.ci_queue_running_after,
      ci_queue_pending_after: driver.ci_queue_pending_after,
      ci_queue_replaced: driver.ci_queue_replaced,
      ci_job_runs: driver.ci_job_runs,
      ci_syn_base_plan: driver.ci_syn_base_plan.clone(),
      ci_syn_verdict: driver.ci_syn_verdict.clone(),
      ci_syn_passes: driver.ci_syn_passes,
      ci_exceeds_margin: driver.ci_exceeds_margin,
    })
  }
}

fn value_of(val: Val) -> Result<Value> {
  Ok(match val.kind {
    | Kind::Undefined => Value::Undefined,
    | Kind::Null => Value::Null,
    | Kind::Bool => Value::Boolean(val.id != 0),
    | Kind::Number => Value::Number(u64::try_from(val.id)?),
    | Kind::Text => Value::Text(u32::try_from(val.id)?),
    | Kind::Object => Value::Object(u32::try_from(val.id)?),
  })
}

fn val_of(value: Value) -> Val {
  match value {
    | Value::Undefined => Val { kind: Kind::Undefined, id: 0 },
    | Value::Null => Val { kind: Kind::Null, id: 0 },
    | Value::Boolean(value) => Val { kind: Kind::Bool, id: i64::from(value) },
    | Value::Number(value) => Val { kind: Kind::Number, id: i64::try_from(value).expect("the model's numbers fit") },
    | Value::Text(id) => Val { kind: Kind::Text, id: i64::from(id) },
    | Value::Object(id) => Val { kind: Kind::Object, id: i64::from(id) },
  }
}

fn index(value: i64) -> Result<usize> {
  Ok(usize::try_from(value)?)
}

/// The nodes of the shape with its slots filled, as `fill` of the model makes them.
fn nodes(shape: &[ModelNode], slots: [Val; 3]) -> Result<Vec<Node>> {
  shape
    .iter()
    .map(|node| {
      Ok(match node.op.as_str() {
        | "slot" => Node::Leaf(value_of(slots[index(node.left)?])?),
        | "leaf" => Node::Leaf(value_of(node.leaf)?),
        | "not" => Node::Not(index(node.left)?),
        | "and" => Node::And(index(node.left)?, index(node.right)?),
        | "or" => Node::Or(index(node.left)?, index(node.right)?),
        | "eq" => Node::Equal(index(node.left)?, index(node.right)?),
        | "ne" => Node::NotEqual(index(node.left)?, index(node.right)?),
        | other => return Err(anyhow::anyhow!("unknown op {other:?}")),
      })
    })
    .collect()
}

/// The entries of `entriesOf`. The model's `-1` (the last node of an empty arena) is no node of the arena.
fn entries(kind: &str, len: usize) -> Result<Vec<usize>> {
  Ok(match kind {
    | "last" => vec![len.checked_sub(1).unwrap_or(usize::MAX)],
    | "first-and-last" => vec![0, len.checked_sub(1).unwrap_or(usize::MAX)],
    | "none" => vec![],
    | "outside" => vec![len],
    | other => return Err(anyhow::anyhow!("unknown entry kind {other:?}")),
  })
}

fn names(list: &NameList) -> Result<Option<Vec<u32>>> {
  if !list.listed {
    return Ok(None);
  }
  Ok(Some(list.names.iter().map(|name| u32::try_from(*name)).collect::<core::result::Result<_, _>>()?))
}

fn name(name: Name) -> Result<Option<u32>> {
  Ok(if name.present { Some(u32::try_from(name.id)?) } else { None })
}

const fn outcome_name(outcome: Option<Outcome>) -> &'static str {
  match outcome {
    | Some(Outcome::NoRun) => "NoRun",
    | Some(Outcome::Skipped) => "Skipped",
    | Some(Outcome::Evaluated) => "Evaluated",
    | None => "Invalid",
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

const fn veil_source_name(source: VeilBaseSource) -> &'static str {
  match source {
    | VeilBaseSource::PullRequest => "PullRequest",
    | VeilBaseSource::MergeGroup => "MergeGroup",
    | VeilBaseSource::None => "None",
  }
}

const fn reason_name(reason: Reason) -> &'static str {
  match reason {
    | Reason::NoBase => "NoBase",
    | Reason::Changed => "Changed",
    | Reason::Unchanged => "Unchanged",
  }
}

const fn sweep_decision_name(decision: Decision) -> &'static str {
  match decision {
    | Decision::Cancel => "Cancel",
    | Decision::Keep => "Keep",
  }
}

fn branch_status_of(name: &str) -> Result<BranchStatus> {
  Ok(match name {
    | "Live" => BranchStatus::Live,
    | "Gone" => BranchStatus::Gone,
    | "Unknown" => BranchStatus::Unknown,
    | other => return Err(anyhow::anyhow!("unknown branch status {other:?}")),
  })
}

fn issue_state_of(name: &str) -> Result<IssueState> {
  Ok(match name {
    | "Open" => IssueState::Open,
    | "Closed" => IssueState::Closed,
    | "Unknown" => IssueState::Unknown,
    | other => return Err(anyhow::anyhow!("unknown issue state {other:?}")),
  })
}

const fn entry_verdict_name(verdict: EntryVerdict) -> &'static str {
  match verdict {
    | EntryVerdict::AllowOpenIssue => "AllowOpenIssue",
    | EntryVerdict::AllowAllowlisted => "AllowAllowlisted",
    | EntryVerdict::RejectMissingReason => "RejectMissingReason",
    | EntryVerdict::RejectClosedIssue => "RejectClosedIssue",
    | EntryVerdict::RejectUnknownIssue => "RejectUnknownIssue",
    | EntryVerdict::RejectUnlistedReason => "RejectUnlistedReason",
  }
}

const fn audit_verdict_name(verdict: AuditVerdict) -> &'static str {
  match verdict {
    | AuditVerdict::Pass => "Pass",
    | AuditVerdict::FailApiError => "FailApiError",
    | AuditVerdict::FailRejectedEntries => "FailRejectedEntries",
    | AuditVerdict::FailStaleAllowlist => "FailStaleAllowlist",
    | AuditVerdict::FailRejectedAndStale => "FailRejectedAndStale",
  }
}

const fn daily_action_name(action: IssueAction) -> &'static str {
  match action {
    | IssueAction::NoOp => "NoOp",
    | IssueAction::OpenIssue => "OpenIssue",
    | IssueAction::UpdateIssue => "UpdateIssue",
    | IssueAction::CloseIssue => "CloseIssue",
    | IssueAction::FailApiError => "FailApiError",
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

fn ci_job_of(name: &str) -> Result<CiJob> {
  Ok(match name {
    | "Check" => CiJob::Check,
    | "Quint" => CiJob::Quint,
    | "Veil" => CiJob::Veil,
    | "Aislop" => CiJob::Aislop,
    | "Lean" => CiJob::Lean,
    | "QntMutants" => CiJob::QntMutants,
    | other => return Err(anyhow::anyhow!("driver parse failed: action=decideCiCheck unknown CI job {other:?}")),
  })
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

/// The seven results of `gateResults` of the model: all `success`, all `success` but the one at `at`, or the picks.
fn gate_results(shape: &str, at: i64, bad: &str, picks: [String; 7]) -> Result<[String; 7]> {
  Ok(match shape {
    | "all" => core::array::from_fn(|_| "success".to_owned()),
    | "one" => {
      let at = index(at)?;
      core::array::from_fn(|index| if index == at { bad.to_owned() } else { "success".to_owned() })
    },
    | "any" => picks,
    | other => return Err(anyhow::anyhow!("driver parse failed: action=decideGate unknown gate shape {other:?}")),
  })
}

/// The event that the model sent: the shape and the values of the `if:` expressions, the entries, and the
/// subscription.
struct Fired {
  shape: Vec<ModelNode>,
  slots: [Val; 3],
  entry_kind: String,
  listed: bool,
  types: NameList,
  action: Name,
  branches: NameList,
  base: Name,
}

impl WorkflowDriver {
  fn fire_trigger(&mut self, fired: &Fired) -> Result {
    let nodes = nodes(&fired.shape, fired.slots)?;
    let entries = entries(&fired.entry_kind, nodes.len())?;
    let types = names(&fired.types)?;
    let branches = names(&fired.branches)?;
    self.trigger_subscribed =
      subscribed(fired.listed, types.as_deref(), name(fired.action)?, branches.as_deref(), name(fired.base)?);
    self.trigger_values = match evaluate(&nodes) {
      | Some(values) => values[..nodes.len()].iter().copied().map(val_of).collect(),
      | None => Vec::new(),
    };
    self.trigger_outcome = outcome_name(decide(self.trigger_subscribed, &nodes, &entries)).to_owned();
    Ok(())
  }

  fn check_checkout(&mut self, header: &[String], first_parents: &[String], base: &str, head: &str, commit: &str) {
    let header = header.join("\n");
    let first_parents = first_parents.join("\n");
    self.test_merge_ok = test_merge(header.as_bytes(), base.as_bytes(), head.as_bytes());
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
    // 観測の項目は2つなので、それより多く求められたら判断が止まっていない。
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

  fn decide_veil(&mut self, event: &str, base: &str, base_is_commit: bool, changed: &[String]) -> Result {
    let source = VeilBaseSource::of(event.as_bytes());
    let chosen = if source == VeilBaseSource::None { "" } else { base };
    let listing: Vec<u8> = changed.iter().flat_map(|path| path.bytes().chain([0])).collect();
    self.veil_source = veil_source_name(source).to_owned();
    self.veil_relevant = veil_changes::any_relevant(&listing);
    let mut observations = Observations::NONE;
    for _ in 0..4 {
      match veil_changes::decide(chosen.as_bytes(), &observations) {
        | Step::Finish(reason) => {
          self.veil_run = reason.runs();
          self.veil_reason = reason_name(reason).to_owned();
          return Ok(());
        },
        | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(base_is_commit),
        | Step::Observe(Need::RelevantChange) => observations.relevant_change = Some(self.veil_relevant),
      }
    }
    Err(anyhow::anyhow!("veil decide did not finish for {event:?} {base:?}"))
  }

  fn read_queue(&mut self, head_ref: &str, result: &str) {
    self.queue_number = queue_pr_number(head_ref.as_bytes())
      .and_then(|(start, end)| head_ref.get(start..end))
      .unwrap_or_default()
      .to_owned();
    self.status_success = succeeded(result.as_bytes());
  }

  #[allow(clippy::too_many_arguments)]
  fn decide_sweep(
    &mut self,
    own_branch_live: bool,
    branch_status: &str,
    run_id: i64,
    own_run_id: i64,
    created_at: i64,
    own_created_at: i64,
    event: &str,
    status: &str,
    head_branch: &str,
    own_head_branch: &str,
  ) -> Result {
    let meta = RunMeta {
      run_id: u64::try_from(run_id)?,
      own_run_id: u64::try_from(own_run_id)?,
      created_at: u64::try_from(created_at)?,
      own_created_at: u64::try_from(own_created_at)?,
      own_branch_live,
      branch_status: branch_status_of(branch_status)?,
    };
    let decision =
      sweep::decide(meta, event.as_bytes(), status.as_bytes(), head_branch.as_bytes(), own_head_branch.as_bytes());
    self.sweep_decision = sweep_decision_name(decision).to_owned();
    Ok(())
  }

  #[allow(clippy::too_many_arguments)]
  fn decide_ignored_tests(
    &mut self,
    has_reason: bool,
    has_issue_ref: bool,
    issue_state: &str,
    allowlisted: bool,
    rejected_entries: i64,
    stale_allowlist: i64,
    api_failed: bool,
  ) -> Result {
    let input = EntryInput::new(has_reason, has_issue_ref, issue_state_of(issue_state)?, allowlisted);
    let entry_verdict = ignored_tests::decide_entry(input);
    let audit_verdict =
      ignored_tests::decide_audit(u64::try_from(rejected_entries)?, u64::try_from(stale_allowlist)?, api_failed);
    self.ignored_entry_verdict = entry_verdict_name(entry_verdict).to_owned();
    self.ignored_audit_verdict = audit_verdict_name(audit_verdict).to_owned();
    Ok(())
  }

  fn decide_requirements_trace_daily(
    &mut self,
    trace_ok: bool,
    spec_sections_ok: bool,
    has_matching_open_issue: bool,
    api_failed: bool,
    issue_body: &str,
  ) {
    let input = DailyInput::new(trace_ok, spec_sections_ok, has_matching_open_issue, api_failed);
    let action = requirements_trace_daily::decide(input);
    self.daily_managed_issue = requirements_trace_daily::is_managed_issue(issue_body.as_bytes());
    self.daily_action = daily_action_name(action).to_owned();
    self.daily_mutates_issue = action.mutates_issue();
    self.daily_exits_cleanly = action.exits_cleanly();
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
    job: &str,
    lean_only: bool,
    dispatch_filter: &str,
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
    let filter = DispatchJobFilter::parse(dispatch_filter.as_bytes());
    let job_runs = ci_check::should_run_ci_job(ci_job_of(job)?, workflow_is_ci, event.as_bytes(), lean_only, filter);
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
    self.ci_job_runs = job_runs;
    self.ci_syn_base_plan = syn_check_plan_name(plan).to_owned();
    self.ci_syn_verdict = syn_check_verdict_name(verdict).to_owned();
    self.ci_syn_passes = verdict.passes();
    self.ci_exceeds_margin = ci_check::exceeds_time_margin(u64::try_from(elapsed)?, u64::try_from(timeout_mins)?);
    Ok(())
  }
}

impl Driver for WorkflowDriver {
  type State = WorkflowState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self {
        lean_source: "None".to_owned(),
        lean_run: true,
        veil_source: "None".to_owned(),
        veil_run: true,
        ..Self::default()
      },
      fireTrigger(
        shape: Vec<ModelNode>,
        v0: Val,
        v1: Val,
        v2: Val,
        entry_kind: String,
        listed: bool,
        types: NameList,
        event_action: Name,
        branches: NameList,
        base: Name
      ) => {
        let fired = Fired { shape, slots: [v0, v1, v2], entry_kind, listed, types, action: event_action, branches, base };
        self.fire_trigger(&fired)?;
      },
      fireReviewThreadResolution => {},
      checkCheckout(header: Vec<String>, first_parents: Vec<String>, base: String, head_sha: String, commit: String) => {
        self.check_checkout(&header, &first_parents, &base, &head_sha, &commit);
      },
      decideLean(event: String, base: String, base_is_commit: bool, changed: Vec<String>) => {
        self.decide_lean(&event, &base, base_is_commit, &changed)?;
      },
      decideVeil(event: String, base: String, base_is_commit: bool, changed: Vec<String>) => {
        self.decide_veil(&event, &base, base_is_commit, &changed)?;
      },
      decideGate(
        event: String,
        gate_shape: String,
        gate_at: i64,
        gate_bad: String,
        ci: String,
        check: String,
        quint: String,
        veil: String,
        aislop: String,
        lean: String,
        qnt_mutants: String
      ) => {
        let results =
          gate_results(&gate_shape, gate_at, &gate_bad, [ci, check, quint, veil, aislop, lean, qnt_mutants])?;
        let [ci, check, quint, veil, aislop, lean, qnt_mutants] = results.each_ref().map(|result| result.as_bytes());
        self.gate_passes = all_succeeded(event.as_bytes(), ci, check, quint, veil, aislop, lean, qnt_mutants);
      },
      readQueue(head_ref: String, result: String) => self.read_queue(&head_ref, &result),
      decideSweep(
        own_branch_live: bool,
        branch_status: String,
        run_id: i64,
        own_run_id: i64,
        created_at: i64,
        own_created_at: i64,
        event: String,
        status: String,
        head_branch: String,
        own_head_branch: String
      ) => {
        self.decide_sweep(
          own_branch_live,
          &branch_status,
          run_id,
          own_run_id,
          created_at,
          own_created_at,
          &event,
          &status,
          &head_branch,
          &own_head_branch,
        )?;
      },
      decideIgnoredTests(
        has_reason: bool,
        has_issue_ref: bool,
        issue_state: String,
        allowlisted: bool,
        rejected_entries: i64,
        stale_allowlist: i64,
        api_failed: bool
      ) => {
        self.decide_ignored_tests(
          has_reason,
          has_issue_ref,
          &issue_state,
          allowlisted,
          rejected_entries,
          stale_allowlist,
          api_failed,
        )?;
      },
      decideRequirementsTraceDaily(
        trace_ok: bool,
        spec_sections_ok: bool,
        has_matching_open_issue: bool,
        api_failed: bool,
        issue_body: String
      ) => {
        self.decide_requirements_trace_daily(
          trace_ok,
          spec_sections_ok,
          has_matching_open_issue,
          api_failed,
          &issue_body,
        );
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
        job: String,
        lean_only: bool,
        dispatch_filter: String,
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
          &job,
          lean_only,
          &dispatch_filter,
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

#[quint_run(spec = "../../models/tooling/workflow.qnt", max_samples = 32, max_steps = 32, seed = "42")]
fn workflow_matches_model() -> impl Driver {
  WorkflowDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/workflow.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn workflow_matches_model_with_random_seed() -> impl Driver {
  WorkflowDriver::default()
}
