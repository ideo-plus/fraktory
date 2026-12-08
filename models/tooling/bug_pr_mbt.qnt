// Reference model for `crates/fraktory-tool-decision/src/workflow/bug_pr_mbt`.
// Models bug PR triage, shift-left evidence validation, overall exit-code mapping,
// and closing issue reference extraction boundaries.
module bug_pr_mbt {
  val EVENTS = Set("pull_request", "merge_group", "workflow_dispatch", "other")
  val SINCE_VERDICTS = Set("Enforce", "Grandfathered", "InvalidTimestamp")
  val ISSUE_REF_SAMPLES = Map(
    "closes_hash" -> 135,
    "full_url_same_repo" -> 123,
    "full_url_other_repo" -> 0,
    "inline_backtick" -> 0,
    "fenced_code_block" -> 0,
    "html_comment" -> 0
  )

  pure def evalTriage(
    event: str,
    targetsDefault: bool,
    hasBugLabel: bool,
    closedBugCount: int,
    hasDecl: bool,
    sinceVerdict: str,
    apiFailed: bool
  ): str =
    if (apiFailed) "FailApiError"
    else if (event == "other") "SkipUnsupportedEvent"
    else if (event != "merge_group" and not(targetsDefault)) "SkipNonBug"
    else if (sinceVerdict == "InvalidTimestamp") "FailInvalidTimestamp"
    else if (sinceVerdict == "Grandfathered") "SkipGrandfathered"
    else if (closedBugCount > 0 or hasBugLabel or hasDecl) "Judge"
    else "SkipNonBug"

  pure def triageShouldJudge(decision: str): bool =
    decision == "Judge"

  pure def triageExitsCleanly(decision: str): bool =
    decision == "SkipNonBug" or decision == "SkipGrandfathered" or decision == "SkipUnsupportedEvent"

  pure def evalShiftLeft(
    hasHeading: bool,
    stageCount: int,
    stageValid: bool,
    hasCheck: bool,
    checkValid: bool,
    hasReason: bool,
    reasonValid: bool
  ): str =
    if (not(hasHeading)) "FailMissingHeading"
    else if (stageCount == 0) "FailMissingStage"
    else if (stageCount > 1) "FailDuplicateStage"
    else if (not(stageValid)) "FailInvalidStage"
    else if (hasCheck and hasReason) "FailConflictingCheckAndReason"
    else if (hasReason) (if (reasonValid) "PassWithReason" else "FailInvalidReason")
    else if (hasCheck) (if (checkValid) "PassWithCheck" else "FailInvalidCheckEvidence")
    else "FailMissingCheckAndReason"

  pure def shiftLeftPasses(verdict: str): bool =
    verdict == "PassWithCheck" or verdict == "PassWithReason"

  pure def evalOutcome(triageDecision: str, failedCount: int): str =
    if (triageDecision == "FailApiError") "FailApiError"
    else if (triageDecision == "FailInvalidTimestamp") "FailInvalidTimestamp"
    else if (triageDecision == "Judge") (if (failedCount == 0) "Pass" else "FailShiftLeft")
    else "Skip"

  pure def outcomeExitCode(outcome: str): int =
    if (outcome == "Pass" or outcome == "Skip") 0
    else if (outcome == "FailShiftLeft") 1
    else 2

  var triage_event: str
  var triage_targets_default: bool
  var triage_has_bug_label: bool
  var triage_closed_bug_count: int
  var triage_has_decl: bool
  var triage_since_verdict: str
  var triage_api_failed: bool
  var triage_decision: str
  var triage_should_judge: bool
  var triage_exits_cleanly: bool

  var sl_has_heading: bool
  var sl_stage_count: int
  var sl_stage_valid: bool
  var sl_has_check: bool
  var sl_check_valid: bool
  var sl_has_reason: bool
  var sl_reason_valid: bool
  var sl_verdict: str
  var sl_passes: bool

  var outcome_triage: str
  var outcome_failed_count: int
  var outcome_name: str
  var outcome_exit_code: int

  var ref_sample: str
  var ref_extracted: int

  action init = all {
    triage_event' = "",
    triage_targets_default' = false,
    triage_has_bug_label' = false,
    triage_closed_bug_count' = 0,
    triage_has_decl' = false,
    triage_since_verdict' = "",
    triage_api_failed' = false,
    triage_decision' = "",
    triage_should_judge' = false,
    triage_exits_cleanly' = false,
    sl_has_heading' = false,
    sl_stage_count' = 0,
    sl_stage_valid' = false,
    sl_has_check' = false,
    sl_check_valid' = false,
    sl_has_reason' = false,
    sl_reason_valid' = false,
    sl_verdict' = "",
    sl_passes' = false,
    outcome_triage' = "",
    outcome_failed_count' = 0,
    outcome_name' = "",
    outcome_exit_code' = 0,
    ref_sample' = "",
    ref_extracted' = 0,
  }

  action checkTriage = {
    nondet ev = EVENTS.oneOf()
    nondet targets_def = Bool.oneOf()
    nondet has_bug = Bool.oneOf()
    nondet closed_cnt = Set(0, 1, 2).oneOf()
    nondet has_decl = Bool.oneOf()
    nondet since_v = SINCE_VERDICTS.oneOf()
    nondet api_fail = Bool.oneOf()
    val dec = evalTriage(ev, targets_def, has_bug, closed_cnt, has_decl, since_v, api_fail)
    all {
      triage_event' = ev,
      triage_targets_default' = targets_def,
      triage_has_bug_label' = has_bug,
      triage_closed_bug_count' = closed_cnt,
      triage_has_decl' = has_decl,
      triage_since_verdict' = since_v,
      triage_api_failed' = api_fail,
      triage_decision' = dec,
      triage_should_judge' = triageShouldJudge(dec),
      triage_exits_cleanly' = triageExitsCleanly(dec),
      sl_has_heading' = sl_has_heading,
      sl_stage_count' = sl_stage_count,
      sl_stage_valid' = sl_stage_valid,
      sl_has_check' = sl_has_check,
      sl_check_valid' = sl_check_valid,
      sl_has_reason' = sl_has_reason,
      sl_reason_valid' = sl_reason_valid,
      sl_verdict' = sl_verdict,
      sl_passes' = sl_passes,
      outcome_triage' = outcome_triage,
      outcome_failed_count' = outcome_failed_count,
      outcome_name' = outcome_name,
      outcome_exit_code' = outcome_exit_code,
      ref_sample' = ref_sample,
      ref_extracted' = ref_extracted,
    }
  }

  action checkShiftLeft = {
    nondet heading = Bool.oneOf()
    nondet st_cnt = Set(0, 1, 2).oneOf()
    nondet st_valid = Bool.oneOf()
    nondet has_chk = Bool.oneOf()
    nondet chk_valid = Bool.oneOf()
    nondet has_rsn = Bool.oneOf()
    nondet rsn_valid = Bool.oneOf()
    val v = evalShiftLeft(heading, st_cnt, st_valid, has_chk, chk_valid, has_rsn, rsn_valid)
    all {
      triage_event' = triage_event,
      triage_targets_default' = triage_targets_default,
      triage_has_bug_label' = triage_has_bug_label,
      triage_closed_bug_count' = triage_closed_bug_count,
      triage_has_decl' = triage_has_decl,
      triage_since_verdict' = triage_since_verdict,
      triage_api_failed' = triage_api_failed,
      triage_decision' = triage_decision,
      triage_should_judge' = triage_should_judge,
      triage_exits_cleanly' = triage_exits_cleanly,
      sl_has_heading' = heading,
      sl_stage_count' = st_cnt,
      sl_stage_valid' = st_valid,
      sl_has_check' = has_chk,
      sl_check_valid' = chk_valid,
      sl_has_reason' = has_rsn,
      sl_reason_valid' = rsn_valid,
      sl_verdict' = v,
      sl_passes' = shiftLeftPasses(v),
      outcome_triage' = outcome_triage,
      outcome_failed_count' = outcome_failed_count,
      outcome_name' = outcome_name,
      outcome_exit_code' = outcome_exit_code,
      ref_sample' = ref_sample,
      ref_extracted' = ref_extracted,
    }
  }

  action checkOutcome = {
    nondet tri = Set("Judge", "SkipNonBug", "SkipGrandfathered", "SkipUnsupportedEvent", "FailInvalidTimestamp", "FailApiError").oneOf()
    nondet failed_cnt = Set(0, 1, 3).oneOf()
    val out = evalOutcome(tri, failed_cnt)
    all {
      triage_event' = triage_event,
      triage_targets_default' = triage_targets_default,
      triage_has_bug_label' = triage_has_bug_label,
      triage_closed_bug_count' = triage_closed_bug_count,
      triage_has_decl' = triage_has_decl,
      triage_since_verdict' = triage_since_verdict,
      triage_api_failed' = triage_api_failed,
      triage_decision' = triage_decision,
      triage_should_judge' = triage_should_judge,
      triage_exits_cleanly' = triage_exits_cleanly,
      sl_has_heading' = sl_has_heading,
      sl_stage_count' = sl_stage_count,
      sl_stage_valid' = sl_stage_valid,
      sl_has_check' = sl_has_check,
      sl_check_valid' = sl_check_valid,
      sl_has_reason' = sl_has_reason,
      sl_reason_valid' = sl_reason_valid,
      sl_verdict' = sl_verdict,
      sl_passes' = sl_passes,
      outcome_triage' = tri,
      outcome_failed_count' = failed_cnt,
      outcome_name' = out,
      outcome_exit_code' = outcomeExitCode(out),
      ref_sample' = ref_sample,
      ref_extracted' = ref_extracted,
    }
  }

  action checkIssueRef = {
    nondet sample = ISSUE_REF_SAMPLES.keys().oneOf()
    all {
      triage_event' = triage_event,
      triage_targets_default' = triage_targets_default,
      triage_has_bug_label' = triage_has_bug_label,
      triage_closed_bug_count' = triage_closed_bug_count,
      triage_has_decl' = triage_has_decl,
      triage_since_verdict' = triage_since_verdict,
      triage_api_failed' = triage_api_failed,
      triage_decision' = triage_decision,
      triage_should_judge' = triage_should_judge,
      triage_exits_cleanly' = triage_exits_cleanly,
      sl_has_heading' = sl_has_heading,
      sl_stage_count' = sl_stage_count,
      sl_stage_valid' = sl_stage_valid,
      sl_has_check' = sl_has_check,
      sl_check_valid' = sl_check_valid,
      sl_has_reason' = sl_has_reason,
      sl_reason_valid' = sl_reason_valid,
      sl_verdict' = sl_verdict,
      sl_passes' = sl_passes,
      outcome_triage' = outcome_triage,
      outcome_failed_count' = outcome_failed_count,
      outcome_name' = outcome_name,
      outcome_exit_code' = outcome_exit_code,
      ref_sample' = sample,
      ref_extracted' = ISSUE_REF_SAMPLES.get(sample),
    }
  }

  action step = any {
    checkTriage,
    checkShiftLeft,
    checkOutcome,
    checkIssueRef,
  }

  // GitHub API 失敗時は必ず Fail Closed で FailApiError を返し、判定も正常終了もしない。
  val apiErrorAlwaysFailsClosed =
    (triage_decision != "" and triage_api_failed) implies
      (triage_decision == "FailApiError" and not(triage_should_judge) and not(triage_exits_cleanly))

  // merge_group イベントでバグなしの場合は exit 2 にならず安全スキップ（SkipNonBug）する。
  val mergeGroupNonBugSkipsCleanly =
    (triage_decision != "" and triage_event == "merge_group" and not(triage_api_failed) and
      triage_since_verdict == "Enforce" and triage_closed_bug_count == 0 and
      not(triage_has_bug_label) and not(triage_has_decl)) implies
      (triage_decision == "SkipNonBug" and not(triage_should_judge) and triage_exits_cleanly)

  // --since カットオフより前の PR は SkipGrandfathered で安全スキップする。
  val grandfatheredSkipsBeforeCutoff =
    (triage_decision != "" and not(triage_api_failed) and triage_since_verdict == "Grandfathered" and
      (triage_event == "merge_group" or (triage_event != "other" and triage_targets_default))) implies
      (triage_decision == "SkipGrandfathered" and not(triage_should_judge) and triage_exits_cleanly)

  // 不正な日時形式は必ず Fail Closed（FailInvalidTimestamp）にする。
  val invalidTimestampAlwaysFailsClosed =
    (triage_decision != "" and not(triage_api_failed) and triage_since_verdict == "InvalidTimestamp" and
      (triage_event == "merge_group" or (triage_event != "other" and triage_targets_default))) implies
      (triage_decision == "FailInvalidTimestamp" and not(triage_should_judge) and not(triage_exits_cleanly))

  // shift-left 通過は見出し・一意な有効段・有効な検査または有効な理由の排他的記載の全てを要求する。
  val shiftLeftPassRequiresHeadingStageAndEvidence =
    sl_verdict != "" implies
      (sl_passes iff (
        sl_has_heading and sl_stage_count == 1 and sl_stage_valid and
        ((sl_has_check and sl_check_valid and not(sl_has_reason)) or
         (sl_has_reason and sl_reason_valid and not(sl_has_check)))
      ))

  // 最終結果と終了コード（0: Pass/Skip, 1: FailShiftLeft, 2: Fail Closed）が常に一致する。
  val outcomeExitCodeMatchesVerdict =
    outcome_name != "" implies (
      ((outcome_name == "Pass" or outcome_name == "Skip") iff outcome_exit_code == 0) and
      (outcome_name == "FailShiftLeft" iff outcome_exit_code == 1) and
      ((outcome_name == "FailInvalidTimestamp" or outcome_name == "FailApiError") iff outcome_exit_code == 2)
    )

  // コードブロック・インラインコード・HTML コメント・他リポ URL からは issue 参照を誤抽出しない。
  // 注: Quint 単体では ISSUE_REF_SAMPLES 参照テーブルの整合を宣言する不変条件であり、
  // 実 Rust パーサ（issue_ref::next_closing_issue_ref）との一致は MBT 再生（bug_pr_mbt_mbt.rs）で検証する。
  val issueRefNeverMatchesCodeOrOtherRepo =
    ref_sample != "" implies (ref_extracted == ISSUE_REF_SAMPLES.get(ref_sample))

  // close 対象のバグ issue 件数は常に非負である。
  val closedBugCountNonNegative =
    triage_closed_bug_count >= 0

  val bugPrMbtInvariant = and {
    apiErrorAlwaysFailsClosed,
    mergeGroupNonBugSkipsCleanly,
    grandfatheredSkipsBeforeCutoff,
    invalidTimestampAlwaysFailsClosed,
    shiftLeftPassRequiresHeadingStageAndEvidence,
    outcomeExitCodeMatchesVerdict,
    issueRefNeverMatchesCodeOrOtherRepo,
    closedBugCountNonNegative,
  }
}
