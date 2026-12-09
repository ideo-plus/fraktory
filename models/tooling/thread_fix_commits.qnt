// Reference model for `crates/fraktory-tool-decision/src/workflow/thread_fix_commits`.
// Models merge-group status aggregation (Fail Closed across merge-group-pr, merge-group-review, fix-commits),
// resolved-thread reply verification with follow-up rescue, citation reduction, and REQUIRE_SHA_SINCE cutoff,
// overall check verdict, and fix-word prefix matching.
module thread_fix_commits {
  pure val JOB_RESULTS: Set[str] = Set("success", "failure", "skipped", "cancelled", "")
  pure val SINCE_VERDICTS: Set[str] = Set("Grandfathered", "Enforce", "InvalidTimestamp")
  pure val COUNTS: Set[int] = Set(0, 1)

  pure val FIX_WORD_SAMPLES: str -> bool = Map(
    "taiou_zumi" -> true,
    "taiou_shimashita" -> true,
    "taisho_shimashita" -> true,
    "shusei_zumi" -> true,
    "shusei_shimashita" -> true,
    "naoshimashita" -> true,
    "ws_then_taiou_zumi" -> true,
    "explain_kakunin" -> false,
    "mid_sentence_fix_word" -> false,
    "empty" -> false,
  )

  pure def evalMergeGroupStatus(prResult: str, reviewResult: str, fixCommitsResult: str): str =
    if (prResult != "success") "FailPrResolve"
    else if (reviewResult != "success") "FailReview"
    else if (fixCommitsResult != "success") "FailFixCommits"
    else "Success"

  pure def mergeGroupStatusIsSuccess(verdict: str): bool =
    verdict == "Success"

  pure def evalCleanFollowupRescue(isBot: bool, pushedCount: int, existingUnpushedCount: int): bool =
    not(isBot) and pushedCount > 0 and existingUnpushedCount == 0

  pure def evalHasEffectiveUnpushed(pushedCount: int, existingUnpushedCount: int, nonexistentCount: int): bool =
    existingUnpushedCount > 0 or (pushedCount == 0 and nonexistentCount > 0)

  pure def evalReply(
    isResolved: bool,
    isBot: bool,
    claimsFix: bool,
    pushedCount: int,
    existingUnpushedCount: int,
    nonexistentCount: int,
    rescuedByFollowup: bool,
    sinceVerdict: str,
  ): str =
    if (not(isResolved) or isBot or not(claimsFix)) "Skip"
    else if (rescuedByFollowup) "Pass"
    else if (evalHasEffectiveUnpushed(pushedCount, existingUnpushedCount, nonexistentCount)) "FailUnpushedCommit"
    else if (pushedCount > 0) "Pass"
    else if (sinceVerdict == "Grandfathered") "Pass"
    else if (sinceVerdict == "Enforce") "FailMissingSha"
    else "FailInvalidTimestamp"

  pure def replyAllows(verdict: str): bool =
    verdict == "Skip" or verdict == "Pass"

  pure def evalCheck(apiFailed: bool, unreadThreads: int, violationCount: int): str =
    if (apiFailed) "FailApiError"
    else if (unreadThreads > 0) "FailUnreadReplies"
    else if (violationCount > 0) "FailViolations"
    else "Pass"

  pure def checkPasses(verdict: str): bool =
    verdict == "Pass"

  pure def checkExitCode(verdict: str): int =
    if (verdict == "Pass") 0
    else if (verdict == "FailApiError") 2
    else 1

  var status_pr_result: str
  var status_review_result: str
  var status_fix_commits_result: str
  var status_verdict: str
  var status_is_success: bool

  var reply_is_resolved: bool
  var reply_is_bot: bool
  var reply_claims_fix: bool
  var reply_pushed_count: int
  var reply_existing_unpushed_count: int
  var reply_nonexistent_count: int
  var reply_rescued_by_followup: bool
  var reply_since_verdict: str
  var reply_is_clean_rescue: bool
  var reply_has_effective_unpushed: bool
  var reply_verdict: str
  var reply_allows: bool

  var check_api_failed: bool
  var check_unread_threads: int
  var check_violation_count: int
  var check_verdict: str
  var check_passes: bool
  var check_exit_code: int

  var fix_word_sample: str
  var fix_word_matches: bool

  action init = all {
    status_pr_result' = "",
    status_review_result' = "",
    status_fix_commits_result' = "",
    status_verdict' = "",
    status_is_success' = false,
    reply_is_resolved' = false,
    reply_is_bot' = false,
    reply_claims_fix' = false,
    reply_pushed_count' = 0,
    reply_existing_unpushed_count' = 0,
    reply_nonexistent_count' = 0,
    reply_rescued_by_followup' = false,
    reply_since_verdict' = "",
    reply_is_clean_rescue' = false,
    reply_has_effective_unpushed' = false,
    reply_verdict' = "",
    reply_allows' = false,
    check_api_failed' = false,
    check_unread_threads' = 0,
    check_violation_count' = 0,
    check_verdict' = "",
    check_passes' = false,
    check_exit_code' = 0,
    fix_word_sample' = "",
    fix_word_matches' = false,
  }

  action keepStatus = all {
    status_pr_result' = status_pr_result,
    status_review_result' = status_review_result,
    status_fix_commits_result' = status_fix_commits_result,
    status_verdict' = status_verdict,
    status_is_success' = status_is_success,
  }

  action keepReply = all {
    reply_is_resolved' = reply_is_resolved,
    reply_is_bot' = reply_is_bot,
    reply_claims_fix' = reply_claims_fix,
    reply_pushed_count' = reply_pushed_count,
    reply_existing_unpushed_count' = reply_existing_unpushed_count,
    reply_nonexistent_count' = reply_nonexistent_count,
    reply_rescued_by_followup' = reply_rescued_by_followup,
    reply_since_verdict' = reply_since_verdict,
    reply_is_clean_rescue' = reply_is_clean_rescue,
    reply_has_effective_unpushed' = reply_has_effective_unpushed,
    reply_verdict' = reply_verdict,
    reply_allows' = reply_allows,
  }

  action keepCheck = all {
    check_api_failed' = check_api_failed,
    check_unread_threads' = check_unread_threads,
    check_violation_count' = check_violation_count,
    check_verdict' = check_verdict,
    check_passes' = check_passes,
    check_exit_code' = check_exit_code,
  }

  action keepFixWord = all {
    fix_word_sample' = fix_word_sample,
    fix_word_matches' = fix_word_matches,
  }

  action checkMergeGroupStatus = {
    nondet pr_result = JOB_RESULTS.oneOf()
    nondet review_result = JOB_RESULTS.oneOf()
    nondet fix_commits_result = JOB_RESULTS.oneOf()
    val verdict = evalMergeGroupStatus(pr_result, review_result, fix_commits_result)
    all {
      status_pr_result' = pr_result,
      status_review_result' = review_result,
      status_fix_commits_result' = fix_commits_result,
      status_verdict' = verdict,
      status_is_success' = mergeGroupStatusIsSuccess(verdict),
      keepReply,
      keepCheck,
      keepFixWord,
    }
  }

  pure val REPLY_SHAPES: Set[str] = Set("claim_no_sha", "any")

  action checkReply = {
    nondet reply_shape = REPLY_SHAPES.oneOf()
    nondet raw_is_resolved = Set(true, false).oneOf()
    nondet raw_is_bot = Set(true, false).oneOf()
    nondet raw_claims_fix = Set(true, false).oneOf()
    nondet raw_pushed_count = COUNTS.oneOf()
    nondet raw_existing_unpushed_count = COUNTS.oneOf()
    nondet raw_nonexistent_count = COUNTS.oneOf()
    nondet raw_rescued_by_followup = Set(true, false).oneOf()
    nondet since_verdict = SINCE_VERDICTS.oneOf()
    val is_resolved = if (reply_shape == "claim_no_sha") true else raw_is_resolved
    val is_bot = if (reply_shape == "claim_no_sha") false else raw_is_bot
    val claims_fix = if (reply_shape == "claim_no_sha") true else raw_claims_fix
    val pushed_count = if (reply_shape == "claim_no_sha") 0 else raw_pushed_count
    val existing_unpushed_count = if (reply_shape == "claim_no_sha") 0 else raw_existing_unpushed_count
    val nonexistent_count = if (reply_shape == "claim_no_sha") 0 else raw_nonexistent_count
    val rescued_by_followup = if (reply_shape == "claim_no_sha") false else raw_rescued_by_followup
    val verdict = evalReply(
      is_resolved, is_bot, claims_fix, pushed_count, existing_unpushed_count, nonexistent_count, rescued_by_followup,
      since_verdict,
    )
    all {
      reply_is_resolved' = is_resolved,
      reply_is_bot' = is_bot,
      reply_claims_fix' = claims_fix,
      reply_pushed_count' = pushed_count,
      reply_existing_unpushed_count' = existing_unpushed_count,
      reply_nonexistent_count' = nonexistent_count,
      reply_rescued_by_followup' = rescued_by_followup,
      reply_since_verdict' = since_verdict,
      reply_is_clean_rescue' = evalCleanFollowupRescue(is_bot, pushed_count, existing_unpushed_count),
      reply_has_effective_unpushed' = evalHasEffectiveUnpushed(pushed_count, existing_unpushed_count, nonexistent_count),
      reply_verdict' = verdict,
      reply_allows' = replyAllows(verdict),
      keepStatus,
      keepCheck,
      keepFixWord,
    }
  }

  action checkOverall = {
    nondet api_failed = Set(true, false).oneOf()
    nondet unread_threads = COUNTS.oneOf()
    nondet violation_count = COUNTS.oneOf()
    val verdict = evalCheck(api_failed, unread_threads, violation_count)
    all {
      check_api_failed' = api_failed,
      check_unread_threads' = unread_threads,
      check_violation_count' = violation_count,
      check_verdict' = verdict,
      check_passes' = checkPasses(verdict),
      check_exit_code' = checkExitCode(verdict),
      keepStatus,
      keepReply,
      keepFixWord,
    }
  }

  action checkFixWord = {
    nondet sample = FIX_WORD_SAMPLES.keys().oneOf()
    all {
      fix_word_sample' = sample,
      fix_word_matches' = FIX_WORD_SAMPLES.get(sample),
      keepStatus,
      keepReply,
      keepCheck,
    }
  }

  action step = any {
    checkMergeGroupStatus,
    checkReply,
    checkOverall,
    checkFixWord,
  }

  // ---------- Invariants ----------

  // Fail Closed: merge-group-status succeeds iff all 3 jobs (merge-group-pr, merge-group-review, fix-commits) succeeded.
  val statusSuccessRequiresAllThreeJobs =
    status_verdict != "" implies
      (status_is_success iff
        (status_pr_result == "success" and status_review_result == "success" and status_fix_commits_result == "success"))

  // A resolved non-bot fix-claim reply rescued by a clean follow-up reply in the same thread always passes.
  val followupRescuePassesClaimingReply =
    (reply_verdict != "" and reply_is_resolved and not(reply_is_bot) and reply_claims_fix and reply_rescued_by_followup)
      implies (reply_verdict == "Pass" and reply_allows)

  // A clean follow-up rescue requires a non-bot author, at least one pushed SHA, and zero existing unpushed commits.
  val cleanFollowupRescueRequiresPushedAndNoExistingUnpushed =
    reply_verdict != "" implies
      (reply_is_clean_rescue iff (not(reply_is_bot) and reply_pushed_count > 0 and reply_existing_unpushed_count == 0))

  // A resolved non-bot fix-claim reply (not rescued) with any effective unpushed citation is always rejected.
  val unpushedCommitAlwaysRejected =
    (reply_verdict != "" and reply_is_resolved and not(reply_is_bot) and reply_claims_fix and
      not(reply_rescued_by_followup) and reply_has_effective_unpushed)
      implies (reply_verdict == "FailUnpushedCommit" and not(reply_allows))

  // A resolved non-bot fix-claim reply with a valid pushed SHA and zero existing unpushed commits passes even if nonexistent hex literals appear.
  val validPushedShaCoexistsWithNonexistentLiteral =
    (reply_verdict != "" and reply_is_resolved and not(reply_is_bot) and reply_claims_fix and
      reply_pushed_count > 0 and reply_existing_unpushed_count == 0)
      implies (reply_verdict == "Pass" and reply_allows)

  // A resolved non-bot fix-claim reply (not rescued) citing no SHA is allowed iff grandfathered before REQUIRE_SHA_SINCE.
  val missingShaEnforcedFromCutoff =
    (reply_verdict != "" and reply_is_resolved and not(reply_is_bot) and reply_claims_fix and
      not(reply_rescued_by_followup) and reply_pushed_count == 0 and reply_existing_unpushed_count == 0 and
      reply_nonexistent_count == 0)
      implies (reply_allows iff reply_since_verdict == "Grandfathered")

  // Overall check passes iff API succeeded, unread threads == 0, and violations == 0; exit code matches verdict.
  val checkFailClosedAndExitCode =
    check_verdict != "" implies and {
      check_passes iff (not(check_api_failed) and check_unread_threads == 0 and check_violation_count == 0),
      check_passes implies check_exit_code == 0,
      check_api_failed implies (check_verdict == "FailApiError" and check_exit_code == 2),
      (not(check_api_failed) and not(check_passes)) implies check_exit_code == 1,
    }

  // Counts passed to checkOverall and checkReply are always non-negative.
  val countsNonNegative =
    reply_pushed_count >= 0 and reply_existing_unpushed_count >= 0 and reply_nonexistent_count >= 0 and
      check_unread_threads >= 0 and check_violation_count >= 0

  val threadFixCommitsInvariant = and {
    statusSuccessRequiresAllThreeJobs,
    followupRescuePassesClaimingReply,
    cleanFollowupRescueRequiresPushedAndNoExistingUnpushed,
    unpushedCommitAlwaysRejected,
    validPushedShaCoexistsWithNonexistentLiteral,
    missingShaEnforcedFromCutoff,
    checkFailClosedAndExitCode,
    countsNonNegative,
  }
}
