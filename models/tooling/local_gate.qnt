// ローカル形式検証ゲート（cargo xtask check / .githooks/pre-push / Lean 対象外検査）の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/local_gate、MBT の driver は
// crates/fraktory-tool-decision/tests/local_gate_mbt.rs、Lean の証明は
// verification/lean/FraktoryVerification/Tooling/LocalGate.lean にある。
//
// - 変更ファイルの一覧とモード（通常 / --pre-push / --all）から、実行するフェーズを決める（local_gate::plan）
// - 実行環境と道具の有無から、Fail Closed に実行モードを決める（local_gate::mode）
// - 本番 Rust 変更時の形式検証証拠と Lean 対象外の厳格 4 類（aeneas-unsupported は自己申告拒否）を判定する（local_gate::evidence）
module local_gate {
  // ---------- フェーズ選択（local_gate::plan） ----------

  pure val PATHS: str -> List[str] = Map(
    "crates/fraktory-domain/src/attractor.rs" -> ["crates", "fraktory-domain", "src", "attractor.rs"],
    "crates/fraktory-domain/tests/shape.rs" -> ["crates", "fraktory-domain", "tests", "shape.rs"],
    "crates/fraktory-domain/Cargo.toml" -> ["crates", "fraktory-domain", "Cargo.toml"],
    "crates/fraktory-tool-decision/src/local_gate.rs" -> ["crates", "fraktory-tool-decision", "src", "local_gate.rs"],
    "crates/fraktory-tool-decision/tests/local_gate_mbt.rs" -> ["crates", "fraktory-tool-decision", "tests", "local_gate_mbt.rs"],
    "crates/fraktory-tool-decision/Cargo.toml" -> ["crates", "fraktory-tool-decision", "Cargo.toml"],
    "crates/fraktory-new/src/lib.rs" -> ["crates", "fraktory-new", "src", "lib.rs"],
    "crates/quint-lean/src/lib.rs" -> ["crates", "quint-lean", "src", "lib.rs"],
    "tools/req-trace/src/lib.rs" -> ["tools", "req-trace", "src", "lib.rs"],
    "models/tooling/local_gate.qnt" -> ["models", "tooling", "local_gate.qnt"],
    "verification/lean/FraktoryVerification.lean" -> ["verification", "lean", "FraktoryVerification.lean"],
    "verification/lean-veil/ValueRulesProof.lean" -> ["verification", "lean-veil", "ValueRulesProof.lean"],
    "xtask/src/check.rs" -> ["xtask", "src", "check.rs"],
    "scripts/verify-lean.sh" -> ["scripts", "verify-lean.sh"],
    "mise.toml" -> ["mise.toml"],
    "docs/tooling.md" -> ["docs", "tooling.md"],
  )

  pure def isPrefix(prefix: List[str], l: List[str]): bool =
    prefix.length() <= l.length() and prefix.indices().forall(i => prefix[i] == l[i])

  pure def isProdRust(path: str): bool = {
    val segs = PATHS.get(path)
    segs.length() >= 3 and (segs[0] == "crates" or segs[0] == "tools") and segs[2] == "src"
  }

  pure def isQuintRelevant(path: str): bool = {
    val segs = PATHS.get(path)
    isPrefix(["models"], segs)
      or isProdRust(path)
      or isPrefix(["crates", "fraktory-domain", "tests"], segs)
      or isPrefix(["crates", "fraktory-tool-decision", "tests"], segs)
      or isPrefix(["mise.toml"], segs)
  }

  pure def isLeanRelevant(path: str): bool = {
    val segs = PATHS.get(path)
    isProdRust(path)
      or isPrefix(["crates", "fraktory-domain", "Cargo.toml"], segs)
      or isPrefix(["crates", "fraktory-tool-decision", "Cargo.toml"], segs)
      or isPrefix(["verification", "lean"], segs)
      or isPrefix(["models"], segs)
      or isPrefix(["crates", "quint-lean"], segs)
      or isPrefix(["xtask"], segs)
      or isPrefix(["scripts", "verify-lean.sh"], segs)
      or isPrefix(["mise.toml"], segs)
  }

  pure def isVeilRelevant(path: str): bool = {
    val segs = PATHS.get(path)
    isPrefix(["models"], segs)
      or isPrefix(["verification", "lean-veil"], segs)
      or isPrefix(["mise.toml"], segs)
  }

  pure val CHANGE_SETS: Set[Set[str]] = Set(
    Set(),
    Set("docs/tooling.md"),
    Set("crates/fraktory-domain/src/attractor.rs"),
    Set("crates/fraktory-new/src/lib.rs"),
    Set("tools/req-trace/src/lib.rs"),
    Set("crates/fraktory-domain/tests/shape.rs"),
    Set("crates/fraktory-tool-decision/tests/local_gate_mbt.rs"),
    Set("models/tooling/local_gate.qnt"),
    Set("verification/lean/FraktoryVerification.lean"),
    Set("verification/lean-veil/ValueRulesProof.lean"),
    Set("xtask/src/check.rs"),
    Set("scripts/verify-lean.sh"),
    Set("mise.toml"),
    Set("docs/tooling.md", "models/tooling/local_gate.qnt"),
  )

  var plan_checked: bool
  var plan_run_all: bool
  var plan_pre_push: bool
  var plan_quint_relevant: bool
  var plan_lean_relevant: bool
  var plan_veil_relevant: bool
  var plan_prod_rust: bool
  var plan_rust_fast: bool
  var plan_quint_check: bool
  var plan_mbt: bool
  var plan_quint_verify: bool
  var plan_lean_check_generated: bool
  var plan_lean_build: bool
  var plan_veil: bool
  var plan_formal_evidence: bool

  // ---------- Fail Closed 実行モード判定（local_gate::mode） ----------

  pure def decideMode(
    github_actions: bool,
    ci_env_set: bool,
    guard_env_spoofed: bool,
    hqrc_local: bool,
    phase1_only: bool,
    heavy_queue_held: bool,
    has_remote_check: bool,
    has_heavy_queue: bool,
    needs_formal_tools: bool,
    has_required_tools: bool
  ): str =
    if (github_actions) {
      if (not(phase1_only) and needs_formal_tools and not(has_required_tools)) "Reject:MissingFormalTools"
      else "DirectCi"
    } else if (ci_env_set) {
      "Reject:SpoofedCi"
    } else if (guard_env_spoofed) {
      "Reject:SpoofedGuardEnv"
    } else if (phase1_only) {
      if (heavy_queue_held) "Phase1Direct"
      else if (hqrc_local and not(has_heavy_queue)) "Phase1Direct"
      else if (has_heavy_queue) "Phase1HeavyQueue"
      else "Reject:MissingHeavyQueue"
    } else if (heavy_queue_held) {
      "Reject:NestedHeavyQueue"
    } else if (not(has_heavy_queue)) {
      "Reject:MissingHeavyQueue"
    } else if (needs_formal_tools and not(has_required_tools)) {
      "Reject:MissingFormalTools"
    } else if (not(hqrc_local) and has_remote_check) {
      "HostOrchestrateSpark"
    } else {
      "HostOrchestrateLocal"
    }

  var mode_checked: bool
  var mode_github_actions: bool
  var mode_ci_env_set: bool
  var mode_guard_env_spoofed: bool
  var mode_hqrc_local: bool
  var mode_phase1_only: bool
  var mode_heavy_queue_held: bool
  var mode_has_remote_check: bool
  var mode_has_heavy_queue: bool
  var mode_needs_formal_tools: bool
  var mode_has_required_tools: bool
  var mode_result: str

  // ---------- Lean 対象外の厳格 4 類と証拠判定（local_gate::evidence） ----------

  pure val STRICT_CATEGORIES: Set[str] = Set(
    "concurrency-async",
    "ffi-unsafe-io",
    "ci-docs-non-decider",
    "thin-delegation-only",
  )

  pure val CATEGORIES: Set[str] = Set(
    "concurrency-async",
    "ffi-unsafe-io",
    "ci-docs-non-decider",
    "thin-delegation-only",
    "aeneas-unsupported",
    "refactor-no-logic-change",
    "other",
    "",
  )

  pure def parseExemption(category: str, loc_ok: bool, reason_ok: bool, alt_ok: bool): str =
    if (category == "aeneas-unsupported") "RejectedAeneasUnsupported"
    else if (not(STRICT_CATEGORIES.contains(category))) "InvalidCategory"
    else if (not(loc_ok)) "InvalidLocation"
    else if (not(reason_ok)) "EmptyReason"
    else if (not(alt_ok)) "InvalidAltVerification"
    else "Valid"

  pure def decideEvidence(
    prod_rust_changed: bool,
    covered_by_verification: bool,
    has_valid_exemption: bool,
    has_invalid_exemption: bool
  ): str =
    if (has_invalid_exemption) "RejectedInvalidExemption"
    else if (not(prod_rust_changed)) "NotRequired"
    else if (covered_by_verification or has_valid_exemption) "Passed"
    else "RejectedUncovered"

  var exemption_checked: bool
  var exemption_category: str
  var exemption_loc_ok: bool
  var exemption_reason_ok: bool
  var exemption_alt_ok: bool
  var exemption_parse: str

  var evidence_checked: bool
  var evidence_prod_rust: bool
  var evidence_covered: bool
  var evidence_has_valid: bool
  var evidence_has_invalid: bool
  var evidence_outcome: str

  // ---------- 5. Lean 公理監査（lean_audit） ----------

  pure val AXIOM_NAMES: Set[str] = Set(
    "propext", "Classical.choice", "Quot.sound", "sorryAx", "Lean.ofReduceBool", "Lean.trustCompiler", "customAxiom"
  )

  pure def classifyAxiom(name: str): str =
    if (name == "propext" or name == "Classical.choice" or name == "Quot.sound") "Standard"
    else if (name == "sorryAx") "Sorry"
    else if (name == "Lean.ofReduceBool" or name == "Lean.trustCompiler") "CompilerTrust"
    else "Custom"

  pure def isAxiomAllowed(kind: str, allowlisted: bool): bool =
    if (kind == "Standard") true
    else if (kind == "Custom") allowlisted
    else false

  pure def decideLeanAudit(
    checkedTheorems: int,
    sorryCount: int,
    compilerTrustCount: int,
    disallowedCustomCount: int,
    parseError: bool
  ): str =
    if (parseError) "RejectedParseError"
    else if (checkedTheorems == 0) "RejectedNoTheorems"
    else if (sorryCount > 0) "RejectedSorry"
    else if (compilerTrustCount > 0) "RejectedCompilerTrust"
    else if (disallowedCustomCount > 0) "RejectedCustomAxiom"
    else "Passed"

  var audit_checked: bool
  var audit_axiom_name: str
  var audit_allowlisted: bool
  var audit_axiom_kind: str
  var audit_axiom_allowed: bool
  var audit_theorems: int
  var audit_sorry: int
  var audit_compiler_trust: int
  var audit_custom: int
  var audit_parse_error: bool
  var audit_outcome: str

  // ---------- 6. Apalache 並列数判定（local_gate::mode::parallelism） ----------

  pure val DEFAULT_CI_APALACHE_JOBS: int = 3
  pure val MAX_CI_APALACHE_JOBS: int = 3

  pure def decideApalacheJobsResult(
    github_actions: bool,
    ci_env_set: bool,
    guard_env_spoofed: bool,
    requested_jobs: int
  ): str =
    if (not(github_actions)) {
      if (ci_env_set) "Reject:SpoofedCi"
      else if (guard_env_spoofed) "Reject:SpoofedGuardEnv"
      else "Jobs"
    } else {
      "Jobs"
    }

  pure def decideApalacheJobsCount(
    github_actions: bool,
    ci_env_set: bool,
    guard_env_spoofed: bool,
    requested_jobs: int
  ): int =
    if (not(github_actions)) {
      if (ci_env_set or guard_env_spoofed) 0
      else 1
    } else if (requested_jobs == 0) {
      DEFAULT_CI_APALACHE_JOBS
    } else if (requested_jobs > MAX_CI_APALACHE_JOBS) {
      MAX_CI_APALACHE_JOBS
    } else {
      requested_jobs
    }

  var parallel_checked: bool
  var parallel_github_actions: bool
  var parallel_ci_env_set: bool
  var parallel_guard_env_spoofed: bool
  var parallel_requested: int
  var parallel_result: str
  var parallel_jobs: int

  // ---------- 手 ----------

  action init = all {
    plan_checked' = false,
    plan_run_all' = false,
    plan_pre_push' = false,
    plan_quint_relevant' = false,
    plan_lean_relevant' = false,
    plan_veil_relevant' = false,
    plan_prod_rust' = false,
    plan_rust_fast' = false,
    plan_quint_check' = false,
    plan_mbt' = false,
    plan_quint_verify' = false,
    plan_lean_check_generated' = false,
    plan_lean_build' = false,
    plan_veil' = false,
    plan_formal_evidence' = false,
    mode_checked' = false,
    mode_github_actions' = false,
    mode_ci_env_set' = false,
    mode_guard_env_spoofed' = false,
    mode_hqrc_local' = false,
    mode_phase1_only' = false,
    mode_heavy_queue_held' = false,
    mode_has_remote_check' = false,
    mode_has_heavy_queue' = false,
    mode_needs_formal_tools' = false,
    mode_has_required_tools' = false,
    mode_result' = "",
    exemption_checked' = false,
    exemption_category' = "",
    exemption_loc_ok' = false,
    exemption_reason_ok' = false,
    exemption_alt_ok' = false,
    exemption_parse' = "",
    evidence_checked' = false,
    evidence_prod_rust' = false,
    evidence_covered' = false,
    evidence_has_valid' = false,
    evidence_has_invalid' = false,
    evidence_outcome' = "",
    audit_checked' = false,
    audit_axiom_name' = "",
    audit_allowlisted' = false,
    audit_axiom_kind' = "",
    audit_axiom_allowed' = false,
    audit_theorems' = 0,
    audit_sorry' = 0,
    audit_compiler_trust' = 0,
    audit_custom' = 0,
    audit_parse_error' = false,
    audit_outcome' = "",
    parallel_checked' = false,
    parallel_github_actions' = false,
    parallel_ci_env_set' = false,
    parallel_guard_env_spoofed' = false,
    parallel_requested' = 0,
    parallel_result' = "",
    parallel_jobs' = 0,
  }

  action keepPlan = all {
    plan_checked' = plan_checked,
    plan_run_all' = plan_run_all,
    plan_pre_push' = plan_pre_push,
    plan_quint_relevant' = plan_quint_relevant,
    plan_lean_relevant' = plan_lean_relevant,
    plan_veil_relevant' = plan_veil_relevant,
    plan_prod_rust' = plan_prod_rust,
    plan_rust_fast' = plan_rust_fast,
    plan_quint_check' = plan_quint_check,
    plan_mbt' = plan_mbt,
    plan_quint_verify' = plan_quint_verify,
    plan_lean_check_generated' = plan_lean_check_generated,
    plan_lean_build' = plan_lean_build,
    plan_veil' = plan_veil,
    plan_formal_evidence' = plan_formal_evidence,
  }

  action keepMode = all {
    mode_checked' = mode_checked,
    mode_github_actions' = mode_github_actions,
    mode_ci_env_set' = mode_ci_env_set,
    mode_guard_env_spoofed' = mode_guard_env_spoofed,
    mode_hqrc_local' = mode_hqrc_local,
    mode_phase1_only' = mode_phase1_only,
    mode_heavy_queue_held' = mode_heavy_queue_held,
    mode_has_remote_check' = mode_has_remote_check,
    mode_has_heavy_queue' = mode_has_heavy_queue,
    mode_needs_formal_tools' = mode_needs_formal_tools,
    mode_has_required_tools' = mode_has_required_tools,
    mode_result' = mode_result,
  }

  action keepExemption = all {
    exemption_checked' = exemption_checked,
    exemption_category' = exemption_category,
    exemption_loc_ok' = exemption_loc_ok,
    exemption_reason_ok' = exemption_reason_ok,
    exemption_alt_ok' = exemption_alt_ok,
    exemption_parse' = exemption_parse,
  }

  action keepEvidence = all {
    evidence_checked' = evidence_checked,
    evidence_prod_rust' = evidence_prod_rust,
    evidence_covered' = evidence_covered,
    evidence_has_valid' = evidence_has_valid,
    evidence_has_invalid' = evidence_has_invalid,
    evidence_outcome' = evidence_outcome,
  }

  action keepAudit = all {
    audit_checked' = audit_checked,
    audit_axiom_name' = audit_axiom_name,
    audit_allowlisted' = audit_allowlisted,
    audit_axiom_kind' = audit_axiom_kind,
    audit_axiom_allowed' = audit_axiom_allowed,
    audit_theorems' = audit_theorems,
    audit_sorry' = audit_sorry,
    audit_compiler_trust' = audit_compiler_trust,
    audit_custom' = audit_custom,
    audit_parse_error' = audit_parse_error,
    audit_outcome' = audit_outcome,
  }

  action keepParallel = all {
    parallel_checked' = parallel_checked,
    parallel_github_actions' = parallel_github_actions,
    parallel_ci_env_set' = parallel_ci_env_set,
    parallel_guard_env_spoofed' = parallel_guard_env_spoofed,
    parallel_requested' = parallel_requested,
    parallel_result' = parallel_result,
    parallel_jobs' = parallel_jobs,
  }

  action decidePlan = {
    nondet changed = CHANGE_SETS.oneOf()
    nondet run_all = Set(true, false).oneOf()
    nondet pre_push = Set(true, false).oneOf()
    val qr = changed.exists(p => isQuintRelevant(p))
    val lr = changed.exists(p => isLeanRelevant(p))
    val vr = changed.exists(p => isVeilRelevant(p))
    val pr = changed.exists(p => isProdRust(p))
    all {
      plan_checked' = true,
      plan_run_all' = run_all,
      plan_pre_push' = pre_push,
      plan_quint_relevant' = qr,
      plan_lean_relevant' = lr,
      plan_veil_relevant' = vr,
      plan_prod_rust' = pr,
      plan_rust_fast' = not(pre_push),
      plan_quint_check' = (run_all or qr),
      plan_mbt' = (run_all or qr),
      plan_quint_verify' = (not(pre_push) and (run_all or qr)),
      plan_lean_check_generated' = (run_all or lr),
      plan_lean_build' = (not(pre_push) and (run_all or lr)),
      plan_veil' = (not(pre_push) and (run_all or vr)),
      plan_formal_evidence' = (run_all or pr),
      keepMode,
      keepExemption,
      keepEvidence,
      keepAudit,
      keepParallel,
    }
  }

  action checkMode = {
    nondet github_actions = Set(true, false).oneOf()
    nondet ci_env_set = Set(true, false).oneOf()
    nondet guard_env_spoofed = Set(true, false).oneOf()
    nondet hqrc_local = Set(true, false).oneOf()
    nondet phase1_only = Set(true, false).oneOf()
    nondet heavy_queue_held = Set(true, false).oneOf()
    nondet has_remote_check = Set(true, false).oneOf()
    nondet has_heavy_queue = Set(true, false).oneOf()
    nondet needs_formal_tools = Set(true, false).oneOf()
    nondet has_required_tools = Set(true, false).oneOf()
    all {
      mode_checked' = true,
      mode_github_actions' = github_actions,
      mode_ci_env_set' = ci_env_set,
      mode_guard_env_spoofed' = guard_env_spoofed,
      mode_hqrc_local' = hqrc_local,
      mode_phase1_only' = phase1_only,
      mode_heavy_queue_held' = heavy_queue_held,
      mode_has_remote_check' = has_remote_check,
      mode_has_heavy_queue' = has_heavy_queue,
      mode_needs_formal_tools' = needs_formal_tools,
      mode_has_required_tools' = has_required_tools,
      mode_result' = decideMode(
        github_actions, ci_env_set, guard_env_spoofed, hqrc_local, phase1_only,
        heavy_queue_held, has_remote_check, has_heavy_queue, needs_formal_tools, has_required_tools
      ),
      keepPlan,
      keepExemption,
      keepEvidence,
      keepAudit,
      keepParallel,
    }
  }

  action checkExemption = {
    nondet category = CATEGORIES.oneOf()
    nondet loc_ok = Set(true, false).oneOf()
    nondet reason_ok = Set(true, false).oneOf()
    nondet alt_ok = Set(true, false).oneOf()
    all {
      exemption_checked' = true,
      exemption_category' = category,
      exemption_loc_ok' = loc_ok,
      exemption_reason_ok' = reason_ok,
      exemption_alt_ok' = alt_ok,
      exemption_parse' = parseExemption(category, loc_ok, reason_ok, alt_ok),
      keepPlan,
      keepMode,
      keepEvidence,
      keepAudit,
      keepParallel,
    }
  }

  action checkEvidence = {
    nondet prod_rust_changed = Set(true, false).oneOf()
    nondet covered_by_verification = Set(true, false).oneOf()
    nondet has_valid_exemption = Set(true, false).oneOf()
    nondet has_invalid_exemption = Set(true, false).oneOf()
    all {
      evidence_checked' = true,
      evidence_prod_rust' = prod_rust_changed,
      evidence_covered' = covered_by_verification,
      evidence_has_valid' = has_valid_exemption,
      evidence_has_invalid' = has_invalid_exemption,
      evidence_outcome' = decideEvidence(
        prod_rust_changed, covered_by_verification, has_valid_exemption, has_invalid_exemption
      ),
      keepPlan,
      keepMode,
      keepExemption,
      keepAudit,
      keepParallel,
    }
  }

  action checkLeanAudit = {
    nondet axiom_name = AXIOM_NAMES.oneOf()
    nondet allowlisted = Set(true, false).oneOf()
    nondet checked_theorems = Set(0, 1, 10).oneOf()
    nondet sorry_count = Set(0, 1).oneOf()
    nondet compiler_trust_count = Set(0, 1).oneOf()
    nondet custom_count = Set(0, 1).oneOf()
    nondet parse_error = Set(true, false).oneOf()
    val kind = classifyAxiom(axiom_name)
    all {
      audit_checked' = true,
      audit_axiom_name' = axiom_name,
      audit_allowlisted' = allowlisted,
      audit_axiom_kind' = kind,
      audit_axiom_allowed' = isAxiomAllowed(kind, allowlisted),
      audit_theorems' = checked_theorems,
      audit_sorry' = sorry_count,
      audit_compiler_trust' = compiler_trust_count,
      audit_custom' = custom_count,
      audit_parse_error' = parse_error,
      audit_outcome' = decideLeanAudit(
        checked_theorems, sorry_count, compiler_trust_count, custom_count, parse_error
      ),
      keepPlan,
      keepMode,
      keepExemption,
      keepEvidence,
      keepParallel,
    }
  }

  action checkApalacheParallelism = {
    nondet github_actions = Set(true, false).oneOf()
    nondet ci_env_set = Set(true, false).oneOf()
    nondet guard_env_spoofed = Set(true, false).oneOf()
    nondet requested_jobs = Set(0, 1, 2, 3, 4, 8).oneOf()
    all {
      parallel_checked' = true,
      parallel_github_actions' = github_actions,
      parallel_ci_env_set' = ci_env_set,
      parallel_guard_env_spoofed' = guard_env_spoofed,
      parallel_requested' = requested_jobs,
      parallel_result' = decideApalacheJobsResult(
        github_actions, ci_env_set, guard_env_spoofed, requested_jobs
      ),
      parallel_jobs' = decideApalacheJobsCount(
        github_actions, ci_env_set, guard_env_spoofed, requested_jobs
      ),
      keepPlan,
      keepMode,
      keepExemption,
      keepEvidence,
      keepAudit,
    }
  }

  action step = any { decidePlan, checkMode, checkExemption, checkEvidence, checkLeanAudit, checkApalacheParallelism }

  // ---------- 不変条件 ----------

  // --pre-push では重いフェーズ（rust_fast・Apalache verify-model・lean-build・Veil）を走らせない。
  val prePushSkipsHeavyPhases =
    (plan_checked and plan_pre_push) implies
      (not(plan_rust_fast) and not(plan_quint_verify) and not(plan_lean_build) and not(plan_veil))

  // 通常モード（not pre_push）では Phase 1（Rust/fast）を必ず走らせる。
  val fullModeAlwaysRunsRustFast = (plan_checked and not(plan_pre_push)) implies plan_rust_fast

  // Quint 関係の変更があれば check-model と MBT を走らせ、通常モードなら Apalache も走らせる。
  val quintChangeEnablesQuintAndMbt =
    (plan_checked and plan_quint_relevant) implies
      (plan_quint_check and plan_mbt and (plan_pre_push or plan_quint_verify))

  // Lean 関係の変更があれば check-generated を走らせ、通常モードなら lean-build も走らせる。
  val leanChangeEnablesLean =
    (plan_checked and plan_lean_relevant) implies
      (plan_lean_check_generated and (plan_pre_push or plan_lean_build))

  // Veil 関係の変更があれば通常モードで Veil を走らせる。
  val veilChangeEnablesVeil =
    (plan_checked and plan_veil_relevant and not(plan_pre_push)) implies plan_veil

  // 本番 Rust の変更があれば形式検証証拠を必ず検査する。
  val prodRustChangeEnablesEvidence =
    (plan_checked and plan_prod_rust) implies plan_formal_evidence

  // GITHUB_ACTIONS 未設定で CI 環境変数を立てた場合は必ず拒否する。
  val spoofedCiAlwaysRejected =
    (mode_checked and not(mode_github_actions) and mode_ci_env_set) implies
      mode_result == "Reject:SpoofedCi"

  // 内部ガード環境変数の手打ち迂回は必ず拒否する。
  val spoofedGuardEnvAlwaysRejected =
    (mode_checked and not(mode_github_actions) and not(mode_ci_env_set) and mode_guard_env_spoofed) implies
      mode_result == "Reject:SpoofedGuardEnv"

  // ホスト側オーケストレーションが許可されるのは、非 CI・偽装なし・札外・heavy-queue あり・必要道具ありのときだけ。
  val hostOrchestrationIsFailClosed =
    (mode_result == "HostOrchestrateSpark" or mode_result == "HostOrchestrateLocal") implies and {
      not(mode_github_actions),
      not(mode_ci_env_set),
      not(mode_guard_env_spoofed),
      not(mode_phase1_only),
      not(mode_heavy_queue_held),
      mode_has_heavy_queue,
      not(mode_needs_formal_tools) or mode_has_required_tools,
    }

  // 本物の GitHub Actions で必要道具が揃っていれば直接実行する。
  val realCiWithToolsRunsDirectly =
    (mode_checked and mode_github_actions and (mode_phase1_only or not(mode_needs_formal_tools) or mode_has_required_tools))
      implies mode_result == "DirectCi"

  // aeneas-unsupported は PR 本文・コミットでの自己申告を必ず拒否する（allowlist のみで管理）。
  val aeneasUnsupportedSelfDeclarationRejected =
    (exemption_checked and exemption_category == "aeneas-unsupported") implies
      exemption_parse == "RejectedAeneasUnsupported"

  // 有効な Lean 対象外宣言は、厳格 4 類・実在位置・非空理由・有効な代替検証をすべて満たすときだけ。
  val validExemptionRequiresStrictFourCategories =
    exemption_parse == "Valid" implies and {
      STRICT_CATEGORIES.contains(exemption_category),
      exemption_loc_ok,
      exemption_reason_ok,
      exemption_alt_ok,
    }

  // 無効な Lean 対象外宣言が 1 件でもあれば必ず拒否する。
  val invalidExemptionAlwaysRejected =
    (evidence_checked and evidence_has_invalid) implies evidence_outcome == "RejectedInvalidExemption"

  // 本番 Rust 変更があり、検証対象外かつ有効な宣言もなければ必ず拒否する。
  val uncoveredProdRustRejected =
    (evidence_checked and evidence_prod_rust and not(evidence_covered) and not(evidence_has_valid) and not(evidence_has_invalid))
      implies evidence_outcome == "RejectedUncovered"

  // 本番 Rust 変更があり、無効な宣言がなく、検証対象または有効な宣言があれば通る。
  val coveredOrValidExemptionPasses =
    (evidence_checked and evidence_prod_rust and not(evidence_has_invalid) and (evidence_covered or evidence_has_valid))
      implies evidence_outcome == "Passed"

  // sorryAx とコンパイラ信頼公理はホワイトリストがあっても絶対に許可しない。
  val sorryAndCompilerTrustNeverAllowed =
    (audit_checked and (audit_axiom_kind == "Sorry" or audit_axiom_kind == "CompilerTrust")) implies
      not(audit_axiom_allowed)

  // Lean 監査が通るのは、解析エラーがなく、1 件以上の定理を検査し、禁止公理がすべて 0 件のときだけ。
  val leanAuditPassedRequiresCleanTheorems =
    audit_outcome == "Passed" implies and {
      not(audit_parse_error),
      audit_theorems > 0,
      audit_sorry == 0,
      audit_compiler_trust == 0,
      audit_custom == 0,
    }

  // 非 GitHub Actions（ローカル Mac）では絶対に並列化しない（Jobs(1) または Reject）。
  val localNeverParallelizes =
    (parallel_checked and not(parallel_github_actions)) implies
      (parallel_jobs <= 1 and (parallel_result != "Jobs" or parallel_jobs == 1))

  // GITHUB_ACTIONS 未設定で CI 環境変数を立てた場合は並列数判定でも必ず SpoofedCi で拒否する。
  val spoofedCiNeverParallelizes =
    (parallel_checked and not(parallel_github_actions) and parallel_ci_env_set) implies
      (parallel_result == "Reject:SpoofedCi" and parallel_jobs == 0)

  // 内部ガード環境変数の手打ち迂回は並列数判定でも必ず SpoofedGuardEnv で拒否する。
  val spoofedGuardEnvNeverParallelizes =
    (parallel_checked and not(parallel_github_actions) and not(parallel_ci_env_set) and parallel_guard_env_spoofed) implies
      (parallel_result == "Reject:SpoofedGuardEnv" and parallel_jobs == 0)

  // 本物の GitHub Actions で返される並列数は常に 1 以上 MAX_CI_APALACHE_JOBS 以下。
  val ciParallelismBounded =
    (parallel_checked and parallel_github_actions) implies
      (parallel_result == "Jobs" and parallel_jobs >= 1 and parallel_jobs <= MAX_CI_APALACHE_JOBS)

  val localGateInvariant = and {
    prePushSkipsHeavyPhases,
    fullModeAlwaysRunsRustFast,
    quintChangeEnablesQuintAndMbt,
    leanChangeEnablesLean,
    veilChangeEnablesVeil,
    prodRustChangeEnablesEvidence,
    spoofedCiAlwaysRejected,
    spoofedGuardEnvAlwaysRejected,
    hostOrchestrationIsFailClosed,
    realCiWithToolsRunsDirectly,
    aeneasUnsupportedSelfDeclarationRejected,
    validExemptionRequiresStrictFourCategories,
    invalidExemptionAlwaysRejected,
    uncoveredProdRustRejected,
    coveredOrValidExemptionPasses,
    sorryAndCompilerTrustNeverAllowed,
    leanAuditPassedRequiresCleanTheorems,
    localNeverParallelizes,
    spoofedCiNeverParallelizes,
    spoofedGuardEnvNeverParallelizes,
    ciParallelismBounded,
  }
}
