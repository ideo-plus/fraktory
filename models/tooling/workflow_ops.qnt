// GitHub Actions の運用系ワークフロー判断（マージキュー PR 抽出・スイープ・#[ignore] 監査・日次トレーサビリティ）の参照モデル。
// models/tooling/workflow.qnt から独立した運用系サブシステムを分離し、Apalache の SMT 負荷を削減する（Issue #162）。
// 判断の Rust は crates/fraktory-tool-decision/src/workflow/{queue_ref,required,sweep,ignored_tests,requirements_trace_daily}、
// MBT の driver は crates/fraktory-tool-decision/tests/workflow_ops_mbt.rs、
// Lean の証明は verification/lean/FraktoryVerification/Tooling/Workflow.lean にある。
module workflow_ops {
  // ---------- マージキューの PR ----------

  pure val RESULTS: Set[str] = Set("success", "failure", "cancelled", "skipped", "")

  // head_ref の綴り -> 形。queue は refs/heads/gh-readonly-queue/main/pr- で始まるか、number はその後の数字の並び、
  // dash は数字の後が - か、hex は - の後が1文字以上の小文字の16進数だけで終わるか。
  type QueueRef = { queue: bool, number: str, dash: bool, hex: bool }
  pure val REFS: str -> QueueRef = Map(
    "refs/heads/gh-readonly-queue/main/pr-85-0123abcdef" -> { queue: true, number: "85", dash: true, hex: true },
    "refs/heads/gh-readonly-queue/main/pr-007-f" -> { queue: true, number: "007", dash: true, hex: true },
    "refs/heads/gh-readonly-queue/main/pr-85-0123ABCD" -> { queue: true, number: "85", dash: true, hex: false },
    "refs/heads/gh-readonly-queue/main/pr--abc" -> { queue: true, number: "", dash: true, hex: true },
    "refs/heads/gh-readonly-queue/main/pr-85-" -> { queue: true, number: "85", dash: true, hex: false },
    "refs/heads/gh-readonly-queue/main/pr-85" -> { queue: true, number: "85", dash: false, hex: false },
    "refs/heads/gh-readonly-queue/main/pr-1-2-3" -> { queue: true, number: "1", dash: true, hex: false },
    "refs/heads/gh-readonly-queue/dev/pr-85-abc" -> { queue: false, number: "", dash: false, hex: false },
    "xrefs/heads/gh-readonly-queue/main/pr-85-abc" -> { queue: false, number: "", dash: false, hex: false },
    "" -> { queue: false, number: "", dash: false, hex: false },
  )

  pure def queueNumber(r: QueueRef): str = if (r.queue and r.number != "" and r.dash and r.hex) r.number else ""

  var queue_ref: str
  var queue_number: str
  var review_result: str
  var status_success: bool

  // ---------- 消滅した merge_group 実行のスイープ ----------

  pure val SWEEP_EVENTS: Set[str] = Set("merge_group", "pull_request", "push", "workflow_dispatch", "")
  pure val SWEEP_UNFINISHED: Set[str] = Set("queued", "in_progress", "waiting", "pending", "requested")
  pure val SWEEP_STATUSES: Set[str] = Set("queued", "in_progress", "waiting", "pending", "requested", "completed", "cancelled", "")
  pure val SWEEP_BRANCH_STATUSES: Set[str] = Set("Live", "Gone", "Unknown")
  pure val SWEEP_BRANCHES: str -> bool = Map(
    "gh-readonly-queue/main/pr-100-abc" -> true,
    "gh-readonly-queue/main/pr-101-def" -> true,
    "gh-readonly-queue/" -> false,
    "main" -> false,
    "feat/117-merge-group-sweep" -> false,
    "" -> false,
  )
  pure val SWEEP_RUN_IDS: Set[int] = Set(1, 2)
  pure val SWEEP_TIMES: Set[int] = Set(10, 20, 30)

  pure def sweepDecision(
    ownBranchLive: bool,
    branchStatus: str,
    runId: int,
    ownRunId: int,
    createdAt: int,
    ownCreatedAt: int,
    event: str,
    status: str,
    headBranch: str,
    ownHeadBranch: str,
  ): str =
    if (
      ownBranchLive and
      branchStatus == "Gone" and
      runId != ownRunId and
      createdAt < ownCreatedAt and
      event == "merge_group" and
      SWEEP_UNFINISHED.contains(status) and
      SWEEP_BRANCHES.get(headBranch) and
      headBranch != ownHeadBranch
    ) "Cancel"
    else "Keep"

  var sweep_own_branch_live: bool
  var sweep_branch_status: str
  var sweep_run_id: int
  var sweep_own_run_id: int
  var sweep_created_at: int
  var sweep_own_created_at: int
  var sweep_event: str
  var sweep_status: str
  var sweep_head_branch: str
  var sweep_own_head_branch: str
  var sweep_decision: str

  // ---------- ignored-tests.yml の #[ignore] 理由監査・陳腐化防止（#129） ----------

  pure val IGNORED_ISSUE_STATES: Set[str] = Set("Open", "Closed", "Unknown")
  pure val IGNORED_COUNTS: Set[int] = Set(0, 1, 2)

  pure def ignoredEntryVerdict(hasReason: bool, hasIssueRef: bool, issueState: str, allowlisted: bool): str =
    if (not(hasReason)) "RejectMissingReason"
    else if (hasIssueRef) (
      if (issueState == "Open") "AllowOpenIssue"
      else if (issueState == "Closed") "RejectClosedIssue"
      else "RejectUnknownIssue"
    )
    else if (allowlisted) "AllowAllowlisted"
    else "RejectUnlistedReason"

  pure def ignoredEntryAllows(verdict: str): bool =
    verdict == "AllowOpenIssue" or verdict == "AllowAllowlisted"

  pure def ignoredAuditVerdict(rejectedEntries: int, staleAllowlist: int, apiFailed: bool): str =
    if (apiFailed) "FailApiError"
    else if (rejectedEntries > 0 and staleAllowlist > 0) "FailRejectedAndStale"
    else if (rejectedEntries > 0) "FailRejectedEntries"
    else if (staleAllowlist > 0) "FailStaleAllowlist"
    else "Pass"

  pure def ignoredAuditPasses(verdict: str): bool = verdict == "Pass"

  var ignored_has_reason: bool
  var ignored_has_issue_ref: bool
  var ignored_issue_state: str
  var ignored_allowlisted: bool
  var ignored_entry_verdict: str
  var ignored_rejected_entries: int
  var ignored_stale_allowlist: int
  var ignored_api_failed: bool
  var ignored_audit_verdict: str

  // ---------- requirements-trace-daily.yml の日次トレーサビリティ自動 issue 管理（#133） ----------

  pure val DAILY_BODIES: str -> bool = Map(
    "<!-- fraktory:requirements-trace-daily -->" -> true,
    "日次検査が失敗しました\n\n<!-- fraktory:requirements-trace-daily -->" -> true,
    "<!-- fraktory:requirements-trace-daily -->\n詳細" -> true,
    "prefix <!-- fraktory:requirements-trace-daily --> suffix" -> true,
    "日次の要求トレーサビリティ検査が破綻しています" -> false,
    "<!-- fraktory:requirements-trace-daily" -> false,
    "<!-- fraktory:other-workflow -->" -> false,
    "" -> false,
  )

  pure def dailyAction(
    traceOk: bool,
    specSectionsOk: bool,
    hasMatchingOpenIssue: bool,
    apiFailed: bool,
  ): str =
    if (apiFailed) "FailApiError"
    else if (traceOk and specSectionsOk) (
      if (hasMatchingOpenIssue) "CloseIssue" else "NoOp"
    )
    else if (hasMatchingOpenIssue) "UpdateIssue"
    else "OpenIssue"

  pure def dailyMutatesIssue(act: str): bool =
    act == "OpenIssue" or act == "UpdateIssue" or act == "CloseIssue"

  pure def dailyExitsCleanly(act: str): bool =
    act == "NoOp" or act == "CloseIssue"

  var daily_trace_ok: bool
  var daily_spec_sections_ok: bool
  var daily_has_matching_open_issue: bool
  var daily_api_failed: bool
  var daily_issue_body: str
  var daily_managed_issue: bool
  var daily_action: str
  var daily_mutates_issue: bool
  var daily_exits_cleanly: bool

  // ---------- 手 ----------

  action init = all {
    queue_ref' = "",
    queue_number' = "",
    review_result' = "",
    status_success' = false,
    sweep_own_branch_live' = false,
    sweep_branch_status' = "Unknown",
    sweep_run_id' = 0,
    sweep_own_run_id' = 0,
    sweep_created_at' = 0,
    sweep_own_created_at' = 0,
    sweep_event' = "",
    sweep_status' = "",
    sweep_head_branch' = "",
    sweep_own_head_branch' = "",
    sweep_decision' = "",
    ignored_has_reason' = false,
    ignored_has_issue_ref' = false,
    ignored_issue_state' = "Unknown",
    ignored_allowlisted' = false,
    ignored_entry_verdict' = "",
    ignored_rejected_entries' = 0,
    ignored_stale_allowlist' = 0,
    ignored_api_failed' = false,
    ignored_audit_verdict' = "",
    daily_trace_ok' = false,
    daily_spec_sections_ok' = false,
    daily_has_matching_open_issue' = false,
    daily_api_failed' = false,
    daily_issue_body' = "",
    daily_managed_issue' = false,
    daily_action' = "",
    daily_mutates_issue' = false,
    daily_exits_cleanly' = false,
  }

  action keepQueue = all {
    queue_ref' = queue_ref,
    queue_number' = queue_number,
    review_result' = review_result,
    status_success' = status_success,
  }

  action keepSweep = all {
    sweep_own_branch_live' = sweep_own_branch_live,
    sweep_branch_status' = sweep_branch_status,
    sweep_run_id' = sweep_run_id,
    sweep_own_run_id' = sweep_own_run_id,
    sweep_created_at' = sweep_created_at,
    sweep_own_created_at' = sweep_own_created_at,
    sweep_event' = sweep_event,
    sweep_status' = sweep_status,
    sweep_head_branch' = sweep_head_branch,
    sweep_own_head_branch' = sweep_own_head_branch,
    sweep_decision' = sweep_decision,
  }

  action keepIgnoredTests = all {
    ignored_has_reason' = ignored_has_reason,
    ignored_has_issue_ref' = ignored_has_issue_ref,
    ignored_issue_state' = ignored_issue_state,
    ignored_allowlisted' = ignored_allowlisted,
    ignored_entry_verdict' = ignored_entry_verdict,
    ignored_rejected_entries' = ignored_rejected_entries,
    ignored_stale_allowlist' = ignored_stale_allowlist,
    ignored_api_failed' = ignored_api_failed,
    ignored_audit_verdict' = ignored_audit_verdict,
  }

  action keepRequirementsTraceDaily = all {
    daily_trace_ok' = daily_trace_ok,
    daily_spec_sections_ok' = daily_spec_sections_ok,
    daily_has_matching_open_issue' = daily_has_matching_open_issue,
    daily_api_failed' = daily_api_failed,
    daily_issue_body' = daily_issue_body,
    daily_managed_issue' = daily_managed_issue,
    daily_action' = daily_action,
    daily_mutates_issue' = daily_mutates_issue,
    daily_exits_cleanly' = daily_exits_cleanly,
  }

  action readQueue = {
    nondet head_ref = REFS.keys().oneOf()
    nondet result = RESULTS.oneOf()
    all {
      queue_ref' = head_ref,
      queue_number' = queueNumber(REFS.get(head_ref)),
      review_result' = result,
      status_success' = (result == "success"),
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
    }
  }

  action decideSweep = {
    nondet own_branch_live = Set(true, false).oneOf()
    nondet branch_status = SWEEP_BRANCH_STATUSES.oneOf()
    nondet run_id = SWEEP_RUN_IDS.oneOf()
    nondet own_run_id = SWEEP_RUN_IDS.oneOf()
    nondet created_at = SWEEP_TIMES.oneOf()
    nondet own_created_at = SWEEP_TIMES.oneOf()
    nondet event = SWEEP_EVENTS.oneOf()
    nondet status = SWEEP_STATUSES.oneOf()
    nondet head_branch = SWEEP_BRANCHES.keys().oneOf()
    nondet own_head_branch = SWEEP_BRANCHES.keys().oneOf()
    all {
      sweep_own_branch_live' = own_branch_live,
      sweep_branch_status' = branch_status,
      sweep_run_id' = run_id,
      sweep_own_run_id' = own_run_id,
      sweep_created_at' = created_at,
      sweep_own_created_at' = own_created_at,
      sweep_event' = event,
      sweep_status' = status,
      sweep_head_branch' = head_branch,
      sweep_own_head_branch' = own_head_branch,
      sweep_decision' = sweepDecision(
        own_branch_live, branch_status, run_id, own_run_id, created_at, own_created_at, event, status, head_branch,
        own_head_branch,
      ),
      keepQueue,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
    }
  }

  action decideIgnoredTests = {
    nondet has_reason = Set(true, false).oneOf()
    nondet has_issue_ref = Set(true, false).oneOf()
    nondet issue_state = IGNORED_ISSUE_STATES.oneOf()
    nondet allowlisted = Set(true, false).oneOf()
    nondet rejected_entries = IGNORED_COUNTS.oneOf()
    nondet stale_allowlist = IGNORED_COUNTS.oneOf()
    nondet api_failed = Set(true, false).oneOf()
    all {
      ignored_has_reason' = has_reason,
      ignored_has_issue_ref' = has_issue_ref,
      ignored_issue_state' = issue_state,
      ignored_allowlisted' = allowlisted,
      ignored_entry_verdict' = ignoredEntryVerdict(has_reason, has_issue_ref, issue_state, allowlisted),
      ignored_rejected_entries' = rejected_entries,
      ignored_stale_allowlist' = stale_allowlist,
      ignored_api_failed' = api_failed,
      ignored_audit_verdict' = ignoredAuditVerdict(rejected_entries, stale_allowlist, api_failed),
      keepQueue,
      keepSweep,
      keepRequirementsTraceDaily,
    }
  }

  action decideRequirementsTraceDaily = {
    nondet trace_ok = Set(true, false).oneOf()
    nondet spec_sections_ok = Set(true, false).oneOf()
    nondet has_matching_open_issue = Set(true, false).oneOf()
    nondet api_failed = Set(true, false).oneOf()
    nondet issue_body = DAILY_BODIES.keys().oneOf()
    val act = dailyAction(trace_ok, spec_sections_ok, has_matching_open_issue, api_failed)
    all {
      daily_trace_ok' = trace_ok,
      daily_spec_sections_ok' = spec_sections_ok,
      daily_has_matching_open_issue' = has_matching_open_issue,
      daily_api_failed' = api_failed,
      daily_issue_body' = issue_body,
      daily_managed_issue' = DAILY_BODIES.get(issue_body),
      daily_action' = act,
      daily_mutates_issue' = dailyMutatesIssue(act),
      daily_exits_cleanly' = dailyExitsCleanly(act),
      keepQueue,
      keepSweep,
      keepIgnoredTests,
    }
  }

  action step = any { readQueue, decideSweep, decideIgnoredTests, decideRequirementsTraceDaily }

  // ---------- 不変条件 ----------

  // マージキューの ref から番号を読めるのは、決まった形の ref だけ。
  val queueNumberNeedsQueueRef = queue_number != "" implies {
    val r = REFS.get(queue_ref)
    r.queue and r.dash and r.hex and queue_number == r.number
  }

  // Check unresolved comments に success を載せるのは、再評価が success のときだけ。
  val statusSuccessOnlyOnSuccess = status_success iff review_result == "success"

  // 有効なブランチ・状態不明・自身のブランチが一覧に無いときは絶対にキャンセルしない。
  val sweepNeverCancelsLiveOrUnknownBranch =
    sweep_decision == "Cancel" implies (sweep_own_branch_live and sweep_branch_status == "Gone")

  // 現在の run 自身・現在のブランチ・現在以降の実行は絶対にキャンセルしない。
  val sweepNeverCancelsOwnRunOrBranch =
    sweep_decision == "Cancel" implies
      (sweep_run_id != sweep_own_run_id and sweep_head_branch != sweep_own_head_branch and
        sweep_created_at < sweep_own_created_at)

  // キャンセルするのは未完了の merge_group 実行かつ gh-readonly-queue/ ブランチに限る。
  val sweepCancelsOnlyStaleMergeGroup =
    sweep_decision == "Cancel" implies
      (sweep_event == "merge_group" and SWEEP_UNFINISHED.contains(sweep_status) and
        SWEEP_BRANCHES.get(sweep_head_branch))

  // 条件をすべて満たす消滅済み merge_group 実行は必ずキャンセルする（Keep への退化を防ぐ）。
  val sweepStaleMergeGroupCancels =
    (sweep_decision != "" and sweep_own_branch_live and sweep_branch_status == "Gone" and
      sweep_run_id != sweep_own_run_id and sweep_created_at < sweep_own_created_at and
      sweep_event == "merge_group" and SWEEP_UNFINISHED.contains(sweep_status) and
      SWEEP_BRANCHES.get(sweep_head_branch) and sweep_head_branch != sweep_own_head_branch)
      implies sweep_decision == "Cancel"

  // 理由なし #[ignore] は他の条件にかかわらず無条件拒否する。
  val ignoredMissingReasonAlwaysRejected =
    (ignored_entry_verdict != "" and not(ignored_has_reason)) implies ignored_entry_verdict == "RejectMissingReason"

  // issue 番号付き #[ignore] は OPEN 状態のみ許可し、CLOSED と Unknown（Fail Closed）は拒否する。
  val ignoredIssueRefRequiresOpen =
    (ignored_entry_verdict != "" and ignored_has_reason and ignored_has_issue_ref) implies
      (ignoredEntryAllows(ignored_entry_verdict) iff ignored_issue_state == "Open")

  // issue 番号なしの自由記述 #[ignore] は allowlist 登録済みのみ許可し、未登録は拒否する。
  val ignoredFreeFormRequiresAllowlist =
    (ignored_entry_verdict != "" and ignored_has_reason and not(ignored_has_issue_ref)) implies
      (ignoredEntryAllows(ignored_entry_verdict) iff ignored_allowlisted)

  // 監査全体は API 障害なし・拒否エントリ 0 件・陳腐化 allowlist 0 件のときだけ通過する。
  val ignoredAuditPassesOnlyWhenClean =
    ignored_audit_verdict != "" implies
      (ignoredAuditPasses(ignored_audit_verdict) iff
        (not(ignored_api_failed) and ignored_rejected_entries == 0 and ignored_stale_allowlist == 0))

  // 日次トレーサビリティ: GitHub API 失敗時は Fail Closed で issue を変更せず非 0 終了とする。
  val dailyApiErrorFailsClosed =
    (daily_action != "" and daily_api_failed) implies
      (daily_action == "FailApiError" and not(daily_mutates_issue) and not(daily_exits_cleanly))

  // 日次トレーサビリティ: 両検査成功かつ管理対象 open issue なしの正常時は NoOp（絶対に誤起票・更新・クローズしない）。
  val dailyHealthyWithoutIssueIsNoOp =
    (daily_action != "" and not(daily_api_failed) and daily_trace_ok and daily_spec_sections_ok and
      not(daily_has_matching_open_issue)) implies
      (daily_action == "NoOp" and not(daily_mutates_issue) and daily_exits_cleanly)

  // 日次トレーサビリティ: 検査破綻時は既存の管理対象 open issue があれば UpdateIssue（重複起票禁止）、無ければ OpenIssue。
  val dailyFailureAvoidsDuplicateIssue =
    (daily_action != "" and not(daily_api_failed) and not(daily_trace_ok and daily_spec_sections_ok)) implies
      (if (daily_has_matching_open_issue) daily_action == "UpdateIssue" else daily_action == "OpenIssue")

  // 日次トレーサビリティ: 両検査成功かつ管理対象 open issue ありの回復時は CloseIssue で自動クローズし正常終了する。
  val dailyRecoveryClosesExisting =
    (daily_action != "" and not(daily_api_failed) and daily_trace_ok and daily_spec_sections_ok and
      daily_has_matching_open_issue) implies
      (daily_action == "CloseIssue" and daily_mutates_issue and daily_exits_cleanly)

  // 日次トレーサビリティ: 固有マーカーを持たない無関係な issue は決して管理対象にならない。
  val dailyUnrelatedIssueNeverManaged =
    daily_action != "" implies (daily_managed_issue iff DAILY_BODIES.get(daily_issue_body))

  val workflowOpsInvariant = and {
    queueNumberNeedsQueueRef,
    statusSuccessOnlyOnSuccess,
    sweepNeverCancelsLiveOrUnknownBranch,
    sweepNeverCancelsOwnRunOrBranch,
    sweepCancelsOnlyStaleMergeGroup,
    sweepStaleMergeGroupCancels,
    ignoredMissingReasonAlwaysRejected,
    ignoredIssueRefRequiresOpen,
    ignoredFreeFormRequiresAllowlist,
    ignoredAuditPassesOnlyWhenClean,
    dailyApiErrorFailsClosed,
    dailyHealthyWithoutIssueIsNoOp,
    dailyFailureAvoidsDuplicateIssue,
    dailyRecoveryClosesExisting,
    dailyUnrelatedIssueNeverManaged,
  }
}
