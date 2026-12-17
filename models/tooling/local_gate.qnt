// 形式検証の実行計画、証拠、Lean の公理監査、Apalache の並列数の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/local_gate、MBT の driver は
// crates/fraktory-tool-decision/tests/local_gate_mbt.rs、Lean の証明は
// verification/lean/FraktoryVerification/Tooling/LocalGate.lean にある。
//
// - 変更ファイルの一覧とモード（通常 / --pre-push / --all）から、実行するフェーズを決める（local_gate::plan）
// - GitHub Actions かどうかと指定値から Apalache の並列数を決める（local_gate::mode）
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

  // ---------- Apalache 並列数判定（local_gate::mode::parallelism） ----------

  pure val DEFAULT_CI_APALACHE_JOBS: int = 3
  pure val MAX_CI_APALACHE_JOBS: int = 3

  pure def decideApalacheJobsCount(
    github_actions: bool,
    requested_jobs: int
  ): int =
    if (not(github_actions)) {
      1
    } else if (requested_jobs == 0) {
      DEFAULT_CI_APALACHE_JOBS
    } else if (requested_jobs > MAX_CI_APALACHE_JOBS) {
      MAX_CI_APALACHE_JOBS
    } else {
      requested_jobs
    }

  var parallel_checked: bool
  var parallel_github_actions: bool
  var parallel_requested: int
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
    parallel_requested' = 0,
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
    parallel_requested' = parallel_requested,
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
      keepExemption,
      keepEvidence,
      keepParallel,
    }
  }

  action checkApalacheParallelism = {
    nondet github_actions = Set(true, false).oneOf()
    nondet requested_jobs = Set(0, 1, 2, 3, 4, 8).oneOf()
    all {
      parallel_checked' = true,
      parallel_github_actions' = github_actions,
      parallel_requested' = requested_jobs,
      parallel_jobs' = decideApalacheJobsCount(github_actions, requested_jobs),
      keepPlan,
      keepExemption,
      keepEvidence,
      keepAudit,
    }
  }

  action step = any { decidePlan, checkExemption, checkEvidence, checkLeanAudit, checkApalacheParallelism }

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

  // GitHub Actions の外では常に直列で実行する。
  val localNeverParallelizes =
    (parallel_checked and not(parallel_github_actions)) implies
      parallel_jobs == 1

  // GitHub Actions で返される並列数は常に 1 以上 MAX_CI_APALACHE_JOBS 以下。
  val ciParallelismBounded =
    (parallel_checked and parallel_github_actions) implies
      (parallel_jobs >= 1 and parallel_jobs <= MAX_CI_APALACHE_JOBS)

  val localGateInvariant = and {
    prePushSkipsHeavyPhases,
    fullModeAlwaysRunsRustFast,
    quintChangeEnablesQuintAndMbt,
    leanChangeEnablesLean,
    veilChangeEnablesVeil,
    prodRustChangeEnablesEvidence,
    aeneasUnsupportedSelfDeclarationRejected,
    validExemptionRequiresStrictFourCategories,
    invalidExemptionAlwaysRejected,
    uncoveredProdRustRejected,
    coveredOrValidExemptionPasses,
    sorryAndCompilerTrustNeverAllowed,
    leanAuditPassedRequiresCleanTheorems,
    localNeverParallelizes,
    ciParallelismBounded,
  }
}
