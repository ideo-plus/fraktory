// Wave 7（Issue #154）の Fraktory CI Gate（6/5 ジョブ集約）・Veil 変更判定・CI ジョブ選択の単一正本モデル。
// 変異検査（models/tooling/workflow.mutants.json）および verify-model・workflow_gate_veil_mbt の対象であり、
// 1 回数秒で全変異と不変条件を検証する。
// 対応する Rust 実装は crates/fraktory-tool-decision/src/workflow/{required,veil_changes,ci_check}、
// Lean 4 証明は verification/lean/FraktoryVerification/Tooling/Workflow.lean にある。
module workflow_gate_veil {
  pure val CI_EVENTS: Set[str] = Set("pull_request", "merge_group", "push", "schedule", "workflow_dispatch")
  pure val BASES: str -> bool = Map(
    "" -> false,
    "0000000000000000000000000000000000000000" -> false,
    "0" -> false,
    "20ceb35c3a1f1b0e7bd0d3e8d1c5f9a7b6e4d2c1" -> true,
    "0a" -> true,
  )

  pure def veilBaseSource(event: str): str =
    if (event == "pull_request") "PullRequest"
    else if (event == "merge_group") "MergeGroup"
    else "None"

  pure val VEIL_PATH_RELEVANT: str -> bool = Map(
    "models/attractor/value_rules.qnt" -> true,
    "models/attractor/types.qnt" -> true,
    "models/attractor/value_rules.mutants.json" -> false,
    "models/tooling/gate.qnt" -> false,
    "mise.toml" -> true,
    "mise.toml.bak" -> false,
    "Cargo.toml" -> true,
    "Cargo.lock" -> true,
    ".cargo/config.toml" -> true,
    "rust-toolchain.toml" -> true,
    "xtask/src/weekly.rs" -> true,
    "crates/fraktory-tool-decision/src/lib.rs" -> true,
    "crates/fraktory-tool-decision/src/workflow.rs" -> true,
    "crates/fraktory-tool-decision/src/workflow/veil_changes.rs" -> true,
    "crates/fraktory-tool-decision/src/mutate_model.rs" -> true,
    "crates/fraktory-tool-decision/src/mutate_model/changes.rs" -> true,
    "crates/fraktory-tool-decision/src/mutate_model/changes/relevant.rs" -> true,
    "crates/fraktory-tool-decision/src/gate.rs" -> true,
    "crates/fraktory-tool-decision/src/gate/bytes.rs" -> true,
    "crates/fraktory-tool-decision/Cargo.toml" -> true,
    "crates/fraktory-domain/src/attractor/timeout.rs" -> false,
    ".github/workflows/ci.yml" -> true,
    ".github/workflows/main-pr-ci.yml" -> true,
    ".github/workflows/security.yml" -> false,
    "docs/tooling.md" -> false,
  )

  pure val VEIL_CHANGE_SETS: Set[Set[str]] = Set(
    Set(),
    Set("docs/tooling.md"),
    Set("models/tooling/gate.qnt", "models/attractor/value_rules.mutants.json",
      "crates/fraktory-domain/src/attractor/timeout.rs", "mise.toml.bak", ".github/workflows/security.yml"),
    Set("models/attractor/value_rules.qnt"),
    Set("models/attractor/types.qnt"),
    Set("mise.toml"),
    Set("Cargo.toml"),
    Set("Cargo.lock"),
    Set(".cargo/config.toml"),
    Set("rust-toolchain.toml"),
    Set("xtask/src/weekly.rs"),
    Set("crates/fraktory-tool-decision/src/lib.rs"),
    Set("crates/fraktory-tool-decision/src/workflow.rs"),
    Set("crates/fraktory-tool-decision/src/workflow/veil_changes.rs"),
    Set("crates/fraktory-tool-decision/src/mutate_model.rs"),
    Set("crates/fraktory-tool-decision/src/mutate_model/changes.rs"),
    Set("crates/fraktory-tool-decision/src/mutate_model/changes/relevant.rs"),
    Set("crates/fraktory-tool-decision/src/gate.rs"),
    Set("crates/fraktory-tool-decision/src/gate/bytes.rs"),
    Set("crates/fraktory-tool-decision/Cargo.toml"),
    Set(".github/workflows/ci.yml"),
    Set(".github/workflows/main-pr-ci.yml"),
  )

  pure def veilRelevant(path: str): bool = VEIL_PATH_RELEVANT.get(path)

  pure def veilDecision(base: str, baseIsCommit: bool, changed: Set[str]): (bool, str) =
    if (not(BASES.get(base)) or not(baseIsCommit)) (true, "NoBase")
    else if (changed.exists(path => veilRelevant(path))) (true, "Changed")
    else (false, "Unchanged")

  pure val RESULTS: Set[str] = Set("success", "failure", "cancelled", "skipped", "")
  pure val GATE_EVENTS: Set[str] = Set("pull_request", "merge_group")
  pure val GATE_SHAPES: Set[str] = Set("all", "one", "any")
  pure val NOT_SUCCESS: Set[str] = Set("failure", "cancelled", "skipped", "")

  pure def gateResults(shape: str, at: int, bad: str, picks: List[str]): List[str] =
    if (shape == "all") ["success", "success", "success", "success", "success", "success", "success"]
    else if (shape == "one") [0, 1, 2, 3, 4, 5, 6].foldl([], (rs, i) => rs.append(if (i == at) bad else "success"))
    else picks

  pure def gatePasses(event: str, results: List[str]): bool =
    results.length() == 7 and results.indices().forall(i =>
      if (i == 6 and event == "merge_group") results[i] == "success" or results[i] == ""
      else results[i] == "success"
    )

  pure val CI_CHECK_EVENTS: Set[str] = Set("pull_request", "merge_group", "push", "workflow_dispatch")
  pure val CI_CHECK_JOBS: Set[str] = Set("Check", "Quint", "Veil", "Aislop", "Lean", "QntMutants")
  pure val CI_CHECK_DISPATCH_FILTERS: Set[str] = Set("all", "check", "quint", "veil", "aislop", "lean", "qnt-mutants", "unknown")

  pure def ciJobRuns(job: str, workflowIsCi: bool, event: str, leanOnly: bool, dispatchFilter: str): bool =
    if (leanOnly and job != "Lean") false
    else if (job == "QntMutants" and event == "merge_group") false
    else if (workflowIsCi and event == "workflow_dispatch") (
      dispatchFilter == "all" or
        (dispatchFilter == "check" and job == "Check") or
        (dispatchFilter == "quint" and job == "Quint") or
        (dispatchFilter == "veil" and job == "Veil") or
        (dispatchFilter == "aislop" and job == "Aislop") or
        (dispatchFilter == "lean" and job == "Lean") or
        (dispatchFilter == "qnt-mutants" and job == "QntMutants")
    )
    else true

  var veil_event: str
  var veil_source: str
  var veil_base_named: bool
  var veil_base_is_commit: bool
  var veil_relevant: bool
  var veil_run: bool
  var veil_reason: str

  var gate_event: str
  var gate_results: List[str]
  var gate_passes: bool

  var ci_workflow_is_ci: bool
  var ci_event: str
  var ci_job: str
  var ci_lean_only: bool
  var ci_dispatch_filter: str
  var ci_job_runs: bool

  action init = all {
    veil_event' = "",
    veil_source' = "None",
    veil_base_named' = false,
    veil_base_is_commit' = false,
    veil_relevant' = false,
    veil_run' = true,
    veil_reason' = "",
    gate_event' = "",
    gate_results' = [],
    gate_passes' = false,
    ci_workflow_is_ci' = false,
    ci_event' = "",
    ci_job' = "",
    ci_lean_only' = false,
    ci_dispatch_filter' = "",
    ci_job_runs' = false,
  }

  action keepVeil = all {
    veil_event' = veil_event,
    veil_source' = veil_source,
    veil_base_named' = veil_base_named,
    veil_base_is_commit' = veil_base_is_commit,
    veil_relevant' = veil_relevant,
    veil_run' = veil_run,
    veil_reason' = veil_reason,
  }

  action keepGate = all {
    gate_event' = gate_event,
    gate_results' = gate_results,
    gate_passes' = gate_passes,
  }

  action keepCiJob = all {
    ci_workflow_is_ci' = ci_workflow_is_ci,
    ci_event' = ci_event,
    ci_job' = ci_job,
    ci_lean_only' = ci_lean_only,
    ci_dispatch_filter' = ci_dispatch_filter,
    ci_job_runs' = ci_job_runs,
  }

  action decideVeil = {
    nondet event = CI_EVENTS.oneOf()
    nondet base = BASES.keys().oneOf()
    nondet base_is_commit = Set(true, false).oneOf()
    nondet changed = VEIL_CHANGE_SETS.oneOf()
    val chosen = if (veilBaseSource(event) == "None") "" else base
    val result = veilDecision(chosen, base_is_commit, changed)
    all {
      veil_event' = event,
      veil_source' = veilBaseSource(event),
      veil_base_named' = BASES.get(chosen),
      veil_base_is_commit' = base_is_commit,
      veil_relevant' = changed.exists(path => veilRelevant(path)),
      veil_run' = result._1,
      veil_reason' = result._2,
      keepGate,
      keepCiJob,
    }
  }

  action decideGate = {
    nondet event = GATE_EVENTS.oneOf()
    nondet gate_shape = GATE_SHAPES.oneOf()
    nondet gate_at = 0.to(6).oneOf()
    nondet gate_bad = NOT_SUCCESS.oneOf()
    nondet ci = RESULTS.oneOf()
    nondet check = RESULTS.oneOf()
    nondet quint = RESULTS.oneOf()
    nondet veil = RESULTS.oneOf()
    nondet aislop = RESULTS.oneOf()
    nondet lean = RESULTS.oneOf()
    nondet qnt_mutants = RESULTS.oneOf()
    val results = gateResults(gate_shape, gate_at, gate_bad, [ci, check, quint, veil, aislop, lean, qnt_mutants])
    all {
      gate_event' = event,
      gate_results' = results,
      gate_passes' = gatePasses(event, results),
      keepVeil,
      keepCiJob,
    }
  }

  action decideCiJob = {
    nondet workflow_is_ci = Set(true, false).oneOf()
    nondet event = CI_CHECK_EVENTS.oneOf()
    nondet job = CI_CHECK_JOBS.oneOf()
    nondet lean_only = Set(true, false).oneOf()
    nondet dispatch_filter = CI_CHECK_DISPATCH_FILTERS.oneOf()
    all {
      ci_workflow_is_ci' = workflow_is_ci,
      ci_event' = event,
      ci_job' = job,
      ci_lean_only' = lean_only,
      ci_dispatch_filter' = dispatch_filter,
      ci_job_runs' = ciJobRuns(job, workflow_is_ci, event, lean_only, dispatch_filter),
      keepVeil,
      keepGate,
    }
  }

  action step = any { decideVeil, decideGate, decideCiJob }

  val veilNoBaseRuns = (veil_reason != "" and not(veil_base_named and veil_base_is_commit)) implies veil_run
  val veilOtherEventsRun = (veil_reason != "" and veil_source == "None") implies veil_run
  val veilSkipNeedsNoRelevantChange = not(veil_run) implies not(veil_relevant)
  val veilUnchangedSkips =
    (veil_reason != "" and veil_base_named and veil_base_is_commit and not(veil_relevant)) implies not(veil_run)

  val gatePassesOnlyWhenAllSucceed =
    gate_passes iff (
      gate_results.length() == 7 and gate_results.indices().forall(i =>
        if (i == 6 and gate_event == "merge_group") gate_results[i] == "success" or gate_results[i] == ""
        else gate_results[i] == "success"
      )
    )

  val ciJobLeanOnlySkipsNonLean =
    (ci_job != "" and ci_lean_only and ci_job != "Lean") implies not(ci_job_runs)

  val ciJobMergeGroupSkipsQntMutants =
    (ci_job == "QntMutants" and ci_event == "merge_group") implies not(ci_job_runs)

  val ciJobWorkflowCallUnaffectedByDispatchFilter =
    (ci_job != "" and not(ci_workflow_is_ci) and not(ci_lean_only) and ci_job != "QntMutants") implies ci_job_runs

  val workflowGateVeilInvariant = and {
    veilNoBaseRuns,
    veilOtherEventsRun,
    veilSkipNeedsNoRelevantChange,
    veilUnchangedSkips,
    gatePassesOnlyWhenAllSucceed,
    ciJobLeanOnlySkipsNonLean,
    ciJobMergeGroupSkipsQntMutants,
    ciJobWorkflowCallUnaffectedByDispatchFilter,
  }
}
