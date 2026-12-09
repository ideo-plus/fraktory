// Reference model for `crates/fraktory-tool-decision/src/req_trace`.
// Models tag site validation, tag-to-requirement matching precedence, requirement coverage,
// specification section handling/coverage, and running-test attribute checks.
module req_trace {
  pure val ARTIFACTS: Set[str] = Set("impl", "utest", "qnt", "lean", "unknown")
  pure val STATUSES: Set[str] = Set("Approved", "Draft")
  pure val REVISIONS: Set[int] = Set(1, 2)
  pure val HANDLINGS: Set[str] = Set("Required", "Excluded", "Pending")

  pure def evalTagSite(
    artifact: str,
    pathAdmitted: bool,
    inComment: bool,
    onRunningTest: bool,
    compiledByTestTarget: bool,
  ): str =
    if (artifact == "unknown") "UnknownType"
    else if (not(pathAdmitted)) "Misplaced"
    else if (not(inComment)) "NotInComment"
    else if (artifact == "utest" and not(onRunningTest)) "NotOnRunningTest"
    else if (artifact == "utest" and not(compiledByTestTarget)) "NotCompiledByTestTarget"
    else "Valid"

  pure def evalTagTarget(
    reqFound: bool,
    reqRev: int,
    tagRev: int,
    reqNeeds: bool,
    reqStatus: str,
  ): str =
    if (not(reqFound)) "OrphanedMissing"
    else if (reqRev != tagRev) "OrphanedRevisionMismatch"
    else if (not(reqNeeds)) "Unwanted"
    else if (reqStatus == "Draft") "DraftTarget"
    else "Covers"

  pure def evalRequirementCoverage(status: str, needed: bool, covered: bool): str =
    if (status == "Draft") "DraftSkipped"
    else if (needed and not(covered)) "Uncovered"
    else "Covered"

  pure def evalSectionCoverage(handling: str, isCited: bool): str =
    if (handling == "Required") (if (isCited) "Ok" else "UncitedRequired")
    else if (handling == "Excluded") "Ok"
    else "Pending"

  pure def evalSectionReasonOk(handling: str, reasonEmpty: bool): bool =
    not(handling != "Required" and reasonEmpty)

  pure def evalRunningTest(
    conditional: bool,
    hasTestAttr: bool,
    hasIgnore: bool,
    hasCfg: bool,
    hasCfgAttr: bool,
  ): bool =
    not(conditional) and hasTestAttr and not(hasIgnore) and not(hasCfg) and not(hasCfgAttr)

  var checked_site: bool
  var site_artifact: str
  var site_path_admitted: bool
  var site_in_comment: bool
  var site_on_running_test: bool
  var site_compiled_by_test_target: bool
  var tag_site_verdict: str
  var tag_site_is_valid: bool

  var checked_target: bool
  var target_req_found: bool
  var target_req_rev: int
  var target_tag_rev: int
  var target_req_needs: bool
  var target_req_status: str
  var tag_target_verdict: str
  var tag_target_covers: bool

  var checked_cov: bool
  var cov_status: str
  var cov_needed: bool
  var cov_covered: bool
  var req_cov_verdict: str
  var req_cov_is_defect: bool

  var checked_sec: bool
  var sec_handling: str
  var sec_is_cited: bool
  var sec_reason_empty: bool
  var sec_cov_verdict: str
  var sec_cov_is_defect: bool
  var sec_reason_ok: bool

  var checked_test: bool
  var test_conditional: bool
  var test_has_test_attr: bool
  var test_has_ignore: bool
  var test_has_cfg: bool
  var test_has_cfg_attr: bool
  var test_runs: bool

  action init = all {
    checked_site' = false,
    site_artifact' = "",
    site_path_admitted' = false,
    site_in_comment' = false,
    site_on_running_test' = false,
    site_compiled_by_test_target' = false,
    tag_site_verdict' = "",
    tag_site_is_valid' = false,
    checked_target' = false,
    target_req_found' = false,
    target_req_rev' = 1,
    target_tag_rev' = 1,
    target_req_needs' = false,
    target_req_status' = "Approved",
    tag_target_verdict' = "",
    tag_target_covers' = false,
    checked_cov' = false,
    cov_status' = "Approved",
    cov_needed' = false,
    cov_covered' = false,
    req_cov_verdict' = "",
    req_cov_is_defect' = false,
    checked_sec' = false,
    sec_handling' = "Required",
    sec_is_cited' = false,
    sec_reason_empty' = false,
    sec_cov_verdict' = "",
    sec_cov_is_defect' = false,
    sec_reason_ok' = true,
    checked_test' = false,
    test_conditional' = false,
    test_has_test_attr' = false,
    test_has_ignore' = false,
    test_has_cfg' = false,
    test_has_cfg_attr' = false,
    test_runs' = false,
  }

  action checkTagSite = {
    nondet artifact = ARTIFACTS.oneOf()
    nondet path_admitted = Bool.oneOf()
    nondet in_comment = Bool.oneOf()
    nondet on_running_test = Bool.oneOf()
    nondet compiled_by_test_target = Bool.oneOf()
    val verdict = evalTagSite(artifact, path_admitted, in_comment, on_running_test, compiled_by_test_target)
    all {
      checked_site' = true,
      site_artifact' = artifact,
      site_path_admitted' = path_admitted,
      site_in_comment' = in_comment,
      site_on_running_test' = on_running_test,
      site_compiled_by_test_target' = compiled_by_test_target,
      tag_site_verdict' = verdict,
      tag_site_is_valid' = verdict == "Valid",
      checked_target' = checked_target,
      target_req_found' = target_req_found,
      target_req_rev' = target_req_rev,
      target_tag_rev' = target_tag_rev,
      target_req_needs' = target_req_needs,
      target_req_status' = target_req_status,
      tag_target_verdict' = tag_target_verdict,
      tag_target_covers' = tag_target_covers,
      checked_cov' = checked_cov,
      cov_status' = cov_status,
      cov_needed' = cov_needed,
      cov_covered' = cov_covered,
      req_cov_verdict' = req_cov_verdict,
      req_cov_is_defect' = req_cov_is_defect,
      checked_sec' = checked_sec,
      sec_handling' = sec_handling,
      sec_is_cited' = sec_is_cited,
      sec_reason_empty' = sec_reason_empty,
      sec_cov_verdict' = sec_cov_verdict,
      sec_cov_is_defect' = sec_cov_is_defect,
      sec_reason_ok' = sec_reason_ok,
      checked_test' = checked_test,
      test_conditional' = test_conditional,
      test_has_test_attr' = test_has_test_attr,
      test_has_ignore' = test_has_ignore,
      test_has_cfg' = test_has_cfg,
      test_has_cfg_attr' = test_has_cfg_attr,
      test_runs' = test_runs,
    }
  }

  action checkTagTarget = {
    nondet req_found = Bool.oneOf()
    nondet req_rev = REVISIONS.oneOf()
    nondet tag_rev = REVISIONS.oneOf()
    nondet req_needs = Bool.oneOf()
    nondet req_status = STATUSES.oneOf()
    val verdict = evalTagTarget(req_found, req_rev, tag_rev, req_needs, req_status)
    all {
      checked_site' = checked_site,
      site_artifact' = site_artifact,
      site_path_admitted' = site_path_admitted,
      site_in_comment' = site_in_comment,
      site_on_running_test' = site_on_running_test,
      site_compiled_by_test_target' = site_compiled_by_test_target,
      tag_site_verdict' = tag_site_verdict,
      tag_site_is_valid' = tag_site_is_valid,
      checked_target' = true,
      target_req_found' = req_found,
      target_req_rev' = req_rev,
      target_tag_rev' = tag_rev,
      target_req_needs' = req_needs,
      target_req_status' = req_status,
      tag_target_verdict' = verdict,
      tag_target_covers' = verdict == "Covers",
      checked_cov' = checked_cov,
      cov_status' = cov_status,
      cov_needed' = cov_needed,
      cov_covered' = cov_covered,
      req_cov_verdict' = req_cov_verdict,
      req_cov_is_defect' = req_cov_is_defect,
      checked_sec' = checked_sec,
      sec_handling' = sec_handling,
      sec_is_cited' = sec_is_cited,
      sec_reason_empty' = sec_reason_empty,
      sec_cov_verdict' = sec_cov_verdict,
      sec_cov_is_defect' = sec_cov_is_defect,
      sec_reason_ok' = sec_reason_ok,
      checked_test' = checked_test,
      test_conditional' = test_conditional,
      test_has_test_attr' = test_has_test_attr,
      test_has_ignore' = test_has_ignore,
      test_has_cfg' = test_has_cfg,
      test_has_cfg_attr' = test_has_cfg_attr,
      test_runs' = test_runs,
    }
  }

  action checkRequirementCoverage = {
    nondet status = STATUSES.oneOf()
    nondet needed = Bool.oneOf()
    nondet covered = Bool.oneOf()
    val verdict = evalRequirementCoverage(status, needed, covered)
    all {
      checked_site' = checked_site,
      site_artifact' = site_artifact,
      site_path_admitted' = site_path_admitted,
      site_in_comment' = site_in_comment,
      site_on_running_test' = site_on_running_test,
      site_compiled_by_test_target' = site_compiled_by_test_target,
      tag_site_verdict' = tag_site_verdict,
      tag_site_is_valid' = tag_site_is_valid,
      checked_target' = checked_target,
      target_req_found' = target_req_found,
      target_req_rev' = target_req_rev,
      target_tag_rev' = target_tag_rev,
      target_req_needs' = target_req_needs,
      target_req_status' = target_req_status,
      tag_target_verdict' = tag_target_verdict,
      tag_target_covers' = tag_target_covers,
      checked_cov' = true,
      cov_status' = status,
      cov_needed' = needed,
      cov_covered' = covered,
      req_cov_verdict' = verdict,
      req_cov_is_defect' = verdict == "Uncovered",
      checked_sec' = checked_sec,
      sec_handling' = sec_handling,
      sec_is_cited' = sec_is_cited,
      sec_reason_empty' = sec_reason_empty,
      sec_cov_verdict' = sec_cov_verdict,
      sec_cov_is_defect' = sec_cov_is_defect,
      sec_reason_ok' = sec_reason_ok,
      checked_test' = checked_test,
      test_conditional' = test_conditional,
      test_has_test_attr' = test_has_test_attr,
      test_has_ignore' = test_has_ignore,
      test_has_cfg' = test_has_cfg,
      test_has_cfg_attr' = test_has_cfg_attr,
      test_runs' = test_runs,
    }
  }

  action checkSection = {
    nondet handling = HANDLINGS.oneOf()
    nondet is_cited = Bool.oneOf()
    nondet reason_empty = Bool.oneOf()
    val verdict = evalSectionCoverage(handling, is_cited)
    val reason_ok = evalSectionReasonOk(handling, reason_empty)
    all {
      checked_site' = checked_site,
      site_artifact' = site_artifact,
      site_path_admitted' = site_path_admitted,
      site_in_comment' = site_in_comment,
      site_on_running_test' = site_on_running_test,
      site_compiled_by_test_target' = site_compiled_by_test_target,
      tag_site_verdict' = tag_site_verdict,
      tag_site_is_valid' = tag_site_is_valid,
      checked_target' = checked_target,
      target_req_found' = target_req_found,
      target_req_rev' = target_req_rev,
      target_tag_rev' = target_tag_rev,
      target_req_needs' = target_req_needs,
      target_req_status' = target_req_status,
      tag_target_verdict' = tag_target_verdict,
      tag_target_covers' = tag_target_covers,
      checked_cov' = checked_cov,
      cov_status' = cov_status,
      cov_needed' = cov_needed,
      cov_covered' = cov_covered,
      req_cov_verdict' = req_cov_verdict,
      req_cov_is_defect' = req_cov_is_defect,
      checked_sec' = true,
      sec_handling' = handling,
      sec_is_cited' = is_cited,
      sec_reason_empty' = reason_empty,
      sec_cov_verdict' = verdict,
      sec_cov_is_defect' = verdict != "Ok",
      sec_reason_ok' = reason_ok,
      checked_test' = checked_test,
      test_conditional' = test_conditional,
      test_has_test_attr' = test_has_test_attr,
      test_has_ignore' = test_has_ignore,
      test_has_cfg' = test_has_cfg,
      test_has_cfg_attr' = test_has_cfg_attr,
      test_runs' = test_runs,
    }
  }

  action checkRunningTest = {
    nondet conditional = Bool.oneOf()
    nondet has_test_attr = Bool.oneOf()
    nondet has_ignore = Bool.oneOf()
    nondet has_cfg = Bool.oneOf()
    nondet has_cfg_attr = Bool.oneOf()
    val runs = evalRunningTest(conditional, has_test_attr, has_ignore, has_cfg, has_cfg_attr)
    all {
      checked_site' = checked_site,
      site_artifact' = site_artifact,
      site_path_admitted' = site_path_admitted,
      site_in_comment' = site_in_comment,
      site_on_running_test' = site_on_running_test,
      site_compiled_by_test_target' = site_compiled_by_test_target,
      tag_site_verdict' = tag_site_verdict,
      tag_site_is_valid' = tag_site_is_valid,
      checked_target' = checked_target,
      target_req_found' = target_req_found,
      target_req_rev' = target_req_rev,
      target_tag_rev' = target_tag_rev,
      target_req_needs' = target_req_needs,
      target_req_status' = target_req_status,
      tag_target_verdict' = tag_target_verdict,
      tag_target_covers' = tag_target_covers,
      checked_cov' = checked_cov,
      cov_status' = cov_status,
      cov_needed' = cov_needed,
      cov_covered' = cov_covered,
      req_cov_verdict' = req_cov_verdict,
      req_cov_is_defect' = req_cov_is_defect,
      checked_sec' = checked_sec,
      sec_handling' = sec_handling,
      sec_is_cited' = sec_is_cited,
      sec_reason_empty' = sec_reason_empty,
      sec_cov_verdict' = sec_cov_verdict,
      sec_cov_is_defect' = sec_cov_is_defect,
      sec_reason_ok' = sec_reason_ok,
      checked_test' = true,
      test_conditional' = conditional,
      test_has_test_attr' = has_test_attr,
      test_has_ignore' = has_ignore,
      test_has_cfg' = has_cfg,
      test_has_cfg_attr' = has_cfg_attr,
      test_runs' = runs,
    }
  }

  action step = any {
    checkTagSite,
    checkTagTarget,
    checkRequirementCoverage,
    checkSection,
    checkRunningTest,
  }

  val unknownArtifactAlwaysRejected =
    checked_site implies (
      (site_artifact == "unknown") implies (tag_site_verdict == "UnknownType" and not(tag_site_is_valid))
    )

  val utestSiteRequiresRunningAndCompiled =
    checked_site implies (
      (site_artifact == "utest" and tag_site_verdict == "Valid") implies (
        site_path_admitted and site_in_comment and site_on_running_test and site_compiled_by_test_target
      )
    )

  val tagSiteValidIffAllChecksPass =
    checked_site implies (
      (tag_site_verdict == "Valid") iff (
        site_artifact != "unknown"
        and site_path_admitted
        and site_in_comment
        and (site_artifact != "utest" or (site_on_running_test and site_compiled_by_test_target))
      )
    )

  val orphanedAndUnwantedTakePrecedenceOverDraft =
    checked_target implies (
      (not(target_req_found) implies tag_target_verdict == "OrphanedMissing")
      and ((target_req_found and target_req_rev != target_tag_rev) implies tag_target_verdict == "OrphanedRevisionMismatch")
      and ((target_req_found and target_req_rev == target_tag_rev and not(target_req_needs)) implies tag_target_verdict == "Unwanted")
    )

  val draftTargetNeverCovers =
    checked_target implies (
      (target_req_status == "Draft") implies (tag_target_verdict != "Covers" and not(tag_target_covers))
    )

  val tagTargetCoversIffApprovedMatchedNeeded =
    checked_target implies (
      (tag_target_verdict == "Covers") iff (
        target_req_found
        and target_req_rev == target_tag_rev
        and target_req_needs
        and target_req_status == "Approved"
      )
    )

  val draftRequirementNeverUncovered =
    checked_cov implies (
      (cov_status == "Draft") implies (req_cov_verdict == "DraftSkipped" and not(req_cov_is_defect))
    )

  val approvedNeededRequiresCoverage =
    checked_cov implies (
      (req_cov_verdict == "Uncovered") iff (cov_status == "Approved" and cov_needed and not(cov_covered))
    )

  val pendingSectionAlwaysDefect =
    checked_sec implies (
      (sec_handling == "Pending") implies (sec_cov_verdict == "Pending" and sec_cov_is_defect)
    )

  val requiredSectionNeedsCitation =
    checked_sec implies (
      (sec_cov_verdict == "UncitedRequired") iff (sec_handling == "Required" and not(sec_is_cited))
    )

  val nonRequiredSectionNeedsReason =
    checked_sec implies (
      not(sec_reason_ok) iff (sec_handling != "Required" and sec_reason_empty)
    )

  val runningTestForbidsSkipAndConditional =
    checked_test implies (
      test_runs iff (
        not(test_conditional)
        and test_has_test_attr
        and not(test_has_ignore)
        and not(test_has_cfg)
        and not(test_has_cfg_attr)
      )
    )

  val reqTraceInvariant = all {
    unknownArtifactAlwaysRejected,
    utestSiteRequiresRunningAndCompiled,
    tagSiteValidIffAllChecksPass,
    orphanedAndUnwantedTakePrecedenceOverDraft,
    draftTargetNeverCovers,
    tagTargetCoversIffApprovedMatchedNeeded,
    draftRequirementNeverUncovered,
    approvedNeededRequiresCoverage,
    pendingSectionAlwaysDefect,
    requiredSectionNeedsCitation,
    nonRequiredSectionNeedsReason,
    runningTestForbidsSkipAndConditional,
  }
}
