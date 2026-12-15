// CI ワークフローの実行制御（checkout・Lean 変更判定・Wave 6 CI 検査）の参照モデル。
// models/tooling/workflow.qnt から独立した CI サブシステムを分離し、Apalache の SMT 負荷を削減する（Issue #162）。
// 判断の Rust は crates/fraktory-tool-decision/src/workflow/{checkout,lean_changes,ci_check}、
// MBT の driver は crates/fraktory-tool-decision/tests/workflow_ci_mbt.rs、
// Lean の証明は verification/lean/FraktoryVerification/Tooling/Workflow.lean にある。
module workflow_ci {
  // ---------- CI の checkout ----------

  // コミットの見出しの行の並び -> awk が読む親（空の行より前の parent の行の2つ目の欄）。
  pure val HEADERS: List[str] -> List[str] = Map(
    ["tree T", "parent B", "parent H", "author A", "", "message"] -> ["B", "H"],
    ["tree T", "parent H", "parent B", "", "message"] -> ["H", "B"],
    ["tree T", "parent B", "author A", ""] -> ["B"],
    ["tree T", "parent B", "parent H", "parent X", ""] -> ["B", "H", "X"],
    ["tree T", "parent N", "parent H", ""] -> ["N", "H"],
    ["tree T", "parent X", "parent H", ""] -> ["X", "H"],
    ["tree T", "parent ", "parent H", ""] -> ["", "H"],
    ["tree T", "", "parent B", "parent H"] -> [],
    ["tree T", "parent  B", "parent H  ", ""] -> ["B", "H"],
    ["parent B", "parent H"] -> ["B", "H"],
    ["parent B H", "parent H"] -> ["B", "H"],
    ["parentB", "parent H"] -> ["H"],
    [] -> [],
  )
  // B はイベントの名指す main、N は B の次に進んだ main、H は PR の head、X は main に無い枝。
  pure val SHAS: Set[str] = Set("", "B", "H", "X", "N")
  pure val FIRST_PARENT_CHAINS: Set[List[str]] =
    Set([], ["B"], ["X", "B"], ["X", "H"], ["Bextra"], ["N", "B"], ["N"])

  // checkTestMerge が引く第 1 親鎖と main の第 1 親鎖。main は B のままか、N に進んでいる。
  pure val TEST_MERGE_CHAINS: Set[List[str]] = Set(["B"], ["N", "B"], ["X", "B"], ["N"])
  pure val MAIN_CHAINS: Set[List[str]] = Set(["B"], ["N", "B"])

  pure def containsSha(chain: List[str], sha: str): bool = chain.indices().exists(i => chain[i] == sha)

  // ci.yml の Verify pull request test merge parents。
  // main が進んだ直後は、イベントの base が古いまま、GitHub が新しい main に head を重ねたテストマージを作る（#108）。
  // そこで第 1 親（actualBase）は base と同じでなくてよく、base から第 1 親をたどって進んだ main 上のコミットであればよい。
  // firstParents は checkout の第 1 親鎖（git rev-list --first-parent --skip=1 HEAD）で、第 1 親から始まる。
  // mainFirstParents は main の第 1 親鎖（git rev-list --first-parent refs/remotes/origin/main）。
  pure def testMerge(
    parents: List[str],
    base: str,
    headSha: str,
    actualBase: str,
    firstParents: List[str],
    mainFirstParents: List[str],
  ): bool =
    base != "" and headSha != "" and actualBase != "" and parents == [actualBase, headSha] and
      firstParents.length() > 0 and firstParents[0] == actualBase and
      containsSha(firstParents, base) and containsSha(mainFirstParents, actualBase)

  // ci.yml の Verify merge group head（第 1 親鎖検証つき）。
  pure def groupFirstParent(commit: str, base: str, headSha: str, firstParents: List[str]): bool =
    base != "" and headSha != "" and commit == headSha and
      firstParents.indices().exists(i => firstParents[i] == base)

  // ci.yml の Verify pull request test merge parents が outputs.base に書くコミット（#173）。
  // syn-check-guard と formal-evidence はこれと比べる。main への PR ではテストマージの第 1 親で、イベントの base は
  // main が進んだ直後に古いことがある。ほかの枝への PR ではテストマージを確かめず、イベントの base を書く。
  pure val BASE_REFS: Set[str] = Set("main", "release")
  pure def pullRequestBase(baseRef: str): str = if (baseRef == "main") "TestMergeFirstParent" else "EventBase"
  pure def writtenBase(baseRef: str, base: str, actualBase: str, testMergeOk: bool): str =
    if (pullRequestBase(baseRef) == "EventBase") base else if (testMergeOk) actualBase else ""

  var checkout_base_ref: str
  var checkout_written_base: str
  var checkout_parents: List[str]
  var checkout_first_parents: List[str]
  var checkout_main_first_parents: List[str]
  var checkout_actual_base: str
  var checkout_base: str
  var checkout_head: str
  var checkout_commit: str
  var test_merge_ok: bool
  var group_head_ok: bool
  var group_first_parent_ok: bool

  // ---------- CI で Lean の検査を走らせるか ----------

  pure val CI_EVENTS: Set[str] = Set("pull_request", "merge_group", "push", "schedule", "workflow_dispatch")
  // base の綴り -> 名指しているか（空でも、0 だけでもない）。
  pure val BASES: str -> bool = Map(
    "" -> false,
    "0000000000000000000000000000000000000000" -> false,
    "0" -> false,
    "20ceb35c3a1f1b0e7bd0d3e8d1c5f9a7b6e4d2c1" -> true,
    "0a" -> true,
  )

  // イベントから base を選ぶ。結果は Rust の workflow::lean_changes::BaseSource の名前。
  pure def baseSource(event: str): str =
    if (event == "pull_request") "PullRequest"
    else if (event == "merge_group") "MergeGroup"
    else if (event == "push") "Push"
    else "None"

  // 変更したファイルの綴り -> パスの部分の列。
  pure val PATHS: str -> List[str] = Map(
    "crates/fraktory-domain/src/attractor.rs" -> ["crates", "fraktory-domain", "src", "attractor.rs"],
    "crates/fraktory-domain/tests/shape.rs" -> ["crates", "fraktory-domain", "tests", "shape.rs"],
    "crates/fraktory-domain/Cargo.toml" -> ["crates", "fraktory-domain", "Cargo.toml"],
    "crates/fraktory-tool-decision/src/workflow.rs" -> ["crates", "fraktory-tool-decision", "src", "workflow.rs"],
    "crates/fraktory-tool-decision/tests/workflow.rs" -> ["crates", "fraktory-tool-decision", "tests", "workflow.rs"],
    "crates/new-crate/src/lib.rs" -> ["crates", "new-crate", "src", "lib.rs"],
    "crates/new-crate/Cargo.toml" -> ["crates", "new-crate", "Cargo.toml"],
    "crates/new-crate/tests/it.rs" -> ["crates", "new-crate", "tests", "it.rs"],
    "tools/req-trace/src/main.rs" -> ["tools", "req-trace", "src", "main.rs"],
    "tools/req-trace/Cargo.toml" -> ["tools", "req-trace", "Cargo.toml"],
    "tools/req-trace/tests/it.rs" -> ["tools", "req-trace", "tests", "it.rs"],
    "Cargo.toml" -> ["Cargo.toml"],
    "Cargo.lock" -> ["Cargo.lock"],
    "rust-toolchain.toml" -> ["rust-toolchain.toml"],
    "docs/lean-allowlist.tsv" -> ["docs", "lean-allowlist.tsv"],
    "verification/lean/FraktoryVerification.lean" -> ["verification", "lean", "FraktoryVerification.lean"],
    "verification/leanx/a.lean" -> ["verification", "leanx", "a.lean"],
    "mise.toml" -> ["mise.toml"],
    "mise.toml.bak" -> ["mise.toml.bak"],
    "scripts/verify-lean.sh" -> ["scripts", "verify-lean.sh"],
    "scripts/mutate-model-changes.sh" -> ["scripts", "mutate-model-changes.sh"],
    "models/tooling/workflow.qnt" -> ["models", "tooling", "workflow.qnt"],
    "crates/quint-lean/src/lib.rs" -> ["crates", "quint-lean", "src", "lib.rs"],
    "xtask/src/main.rs" -> ["xtask", "src", "main.rs"],
    ".github/actions/quint-evaluator/action.yml" -> [".github", "actions", "quint-evaluator", "action.yml"],
    ".github/workflows/ci.yml" -> [".github", "workflows", "ci.yml"],
    ".github/workflows/main-pr-ci.yml" -> [".github", "workflows", "main-pr-ci.yml"],
    ".github/workflows/security.yml" -> [".github", "workflows", "security.yml"],
    "docs/tooling.md" -> ["docs", "tooling.md"],
  )

  // crates/<any>/src/**, crates/<any>/Cargo.toml, tools/<any>/src/**, tools/<any>/Cargo.toml に当たるか。
  pure def isCrateOrToolRelevant(l: List[str]): bool =
    l.length() >= 3 and (l[0] == "crates" or l[0] == "tools") and (l[2] == "src" or l[2] == "Cargo.toml")

  // Lean の検査に関係するパス。パスがこれと同じか、これの下にあれば関係する（git の pathspec と同じ）。
  pure val LEAN_RELEVANT: Set[List[str]] = Set(
    ["Cargo.toml"],
    ["Cargo.lock"],
    ["rust-toolchain.toml"],
    ["docs", "lean-allowlist.tsv"],
    ["verification", "lean"],
    ["mise.toml"],
    ["scripts", "verify-lean.sh"],
    ["models"],
    ["crates", "quint-lean"],
    ["xtask"],
    [".github", "actions", "quint-evaluator"],
    [".github", "workflows", "ci.yml"],
    [".github", "workflows", "main-pr-ci.yml"],
  )

  pure val CHANGE_SETS: Set[Set[str]] = Set(
    Set(),
    Set("docs/tooling.md"),
    Set("crates/fraktory-domain/tests/shape.rs", "crates/new-crate/tests/it.rs", "tools/req-trace/tests/it.rs",
      "verification/leanx/a.lean", "mise.toml.bak", "scripts/mutate-model-changes.sh",
      ".github/workflows/security.yml", "crates/fraktory-tool-decision/tests/workflow.rs"),
    Set("crates/fraktory-domain/src/attractor.rs"),
    Set("crates/fraktory-domain/Cargo.toml", "docs/tooling.md"),
    Set("crates/fraktory-tool-decision/src/workflow.rs"),
    Set("crates/new-crate/src/lib.rs"),
    Set("crates/new-crate/Cargo.toml"),
    Set("tools/req-trace/src/main.rs"),
    Set("tools/req-trace/Cargo.toml"),
    Set("Cargo.toml"),
    Set("Cargo.lock"),
    Set("rust-toolchain.toml"),
    Set("docs/lean-allowlist.tsv"),
    Set("verification/lean/FraktoryVerification.lean"),
    Set("mise.toml"),
    Set("scripts/verify-lean.sh"),
    Set("models/tooling/workflow.qnt"),
    Set("crates/quint-lean/src/lib.rs"),
    Set("xtask/src/main.rs"),
    Set(".github/actions/quint-evaluator/action.yml"),
    Set(".github/workflows/ci.yml"),
    Set(".github/workflows/main-pr-ci.yml"),
  )

  pure def isPrefix(prefix: List[str], l: List[str]): bool =
    prefix.length() <= l.length() and prefix.indices().forall(i => prefix[i] == l[i])

  pure def leanRelevant(path: str): bool = {
    val segs = PATHS.get(path)
    isCrateOrToolRelevant(segs) or LEAN_RELEVANT.exists(r => isPrefix(r, segs))
  }

  // 走らせるかと、その理由。理由の名前は Rust の workflow::lean_changes::Reason の名前と同じ。
  pure def leanDecision(base: str, baseIsCommit: bool, changed: Set[str]): (bool, str) =
    if (not(BASES.get(base)) or not(baseIsCommit)) (true, "NoBase")
    else if (changed.exists(path => leanRelevant(path))) (true, "Changed")
    else (false, "Unchanged")

  var lean_event: str
  var lean_source: str
  var lean_base_named: bool
  var lean_base_is_commit: bool
  var lean_relevant: bool
  var lean_run: bool
  var lean_reason: str

  // ---------- ci.yml / main-pr-ci.yml の Wave 6 強化（#148） ----------
  //
  // - main-pr-ci.yml の merge_group concurrency（head_sha + run_attempt 分離・cancel-in-progress は PR synchronize 限定）
  // - ci.yml の push: main 直列化（ci-push-main・workflow_call 非干渉・GitHub Actions 1-running + 1-pending 仕様）
  // - syn-check 抑制コメント禁止＋4 イベント base SHA 解決
  // - 80% タイムアウト枠マージン警告
  // （ci.yml の workflow_dispatch inputs.jobs 選択実行は models/tooling/workflow_gate_veil.qnt が正本）

  pure val CI_CHECK_EVENTS: Set[str] = Set("pull_request", "merge_group", "push", "workflow_dispatch")
  pure val CI_CHECK_ACTIONS: Set[str] = Set("", "opened", "synchronize", "reopened", "checks_requested")
  pure val CI_CHECK_ATTEMPTS: Set[int] = Set(1, 2)
  pure val CI_CHECK_ELAPSED: Set[int] = Set(0, 1200, 1201, 1500)
  pure val CI_CHECK_TIMEOUTS: Set[int] = Set(0, 25)
  pure val CI_CHECK_QUEUE_RUNS: Set[int] = Set(0, 1, 2)
  pure val CI_CHECK_INCOMING: Set[int] = Set(3)

  pure def mainPrCiGroup(event: str, attempt: int): str =
    if (event == "merge_group") "MainPrCiMergeGroup"
    else if (event == "pull_request" and attempt == 1) "MainPrCiPullRequest"
    else "MainPrCiIsolatedRun"

  pure def mainPrCiCancel(event: str, act: str): bool =
    event == "pull_request" and act == "synchronize"

  pure def ciGroup(workflowIsCi: bool, event: str, refIsMain: bool, attempt: int): str =
    if (not(workflowIsCi)) "CiIsolatedRun"
    else if (event == "push" and refIsMain and attempt == 1) "CiPushMain"
    else if (event == "pull_request" and attempt == 1) "CiPullRequest"
    else "CiIsolatedRun"

  pure def ciCancel(workflowIsCi: bool, event: str, act: str): bool =
    workflowIsCi and event == "pull_request" and act == "synchronize"

  // GitHub Actions 1-running + 1-pending 仕様:
  // 実行中（running > 0）かつ待機中（pending > 0）の状態で 3 本目の push: main が来たとき、
  // 先頭 1 本（running）は決してキャンセルされず、最新 1 本が中間の pending を置換する。
  pure def pushMainRunningAfter(running: int, incoming: int): int =
    if (running == 0) incoming else running

  pure def pushMainPendingAfter(running: int, incoming: int): int =
    if (running == 0) 0 else incoming

  pure def pushMainReplacedAfter(running: int, pending: int): int =
    if (running > 0 and pending > 0) 1 else 0

  pure def synCheckBasePlan(event: str, baseNamed: bool): str =
    if (event == "pull_request") (if (baseNamed) "ComparePullRequest" else "MissingBase")
    else if (event == "merge_group") (if (baseNamed) "CompareMergeGroup" else "MissingBase")
    else if (event == "push") (if (baseNamed) "ComparePushBefore" else "SkipBaseDiff")
    else if (event == "workflow_dispatch") (if (baseNamed) "CompareDispatchBase" else "SkipBaseDiff")
    else "SkipBaseDiff"

  pure def synCheckGuardVerdict(
    hasSuppression: bool,
    plan: str,
    baseCommitExists: bool,
    baseScriptExists: bool,
    baseViolations: int,
    headViolations: int,
  ): str =
    if (hasSuppression) "SuppressionForbidden"
    else if (headViolations > 0) "HeadViolations"
    else if (plan == "MissingBase") "MissingBase"
    else if (plan == "SkipBaseDiff") "PassSkippedBase"
    else if (not(baseCommitExists)) "MissingBaseCommit"
    else if (not(baseScriptExists)) "MissingBaseScript"
    else if (baseViolations > 0) "BaseRuleViolations"
    else "Pass"

  pure def synCheckPasses(verdict: str): bool =
    verdict == "Pass" or verdict == "PassSkippedBase"

  pure def timeMarginExceeded(elapsed: int, timeoutMins: int): bool =
    timeoutMins > 0 and elapsed > timeoutMins * 48

  var ci_workflow_is_ci: bool
  var ci_event: str
  var ci_ref_is_main: bool
  var ci_action: str
  var ci_attempt: int
  var ci_main_pr_group: str
  var ci_main_pr_cancel: bool
  var ci_group: str
  var ci_cancel: bool
  var ci_queue_running_before: int
  var ci_queue_pending_before: int
  var ci_queue_incoming: int
  var ci_queue_running_after: int
  var ci_queue_pending_after: int
  var ci_queue_replaced: int
  var ci_syn_suppression: bool
  var ci_syn_base_named: bool
  var ci_syn_base_plan: str
  var ci_syn_verdict: str
  var ci_syn_passes: bool
  var ci_elapsed: int
  var ci_timeout_mins: int
  var ci_exceeds_margin: bool

  // ---------- 手 ----------

  action init = all {
    checkout_parents' = [],
    checkout_first_parents' = [],
    checkout_main_first_parents' = [],
    checkout_actual_base' = "",
    checkout_base' = "",
    checkout_head' = "",
    checkout_commit' = "",
    checkout_base_ref' = "",
    checkout_written_base' = "",
    test_merge_ok' = false,
    group_head_ok' = false,
    group_first_parent_ok' = false,
    lean_event' = "",
    lean_source' = "None",
    lean_base_named' = false,
    lean_base_is_commit' = false,
    lean_relevant' = false,
    lean_run' = true,
    lean_reason' = "",
    ci_workflow_is_ci' = false,
    ci_event' = "",
    ci_ref_is_main' = false,
    ci_action' = "",
    ci_attempt' = 1,
    ci_main_pr_group' = "",
    ci_main_pr_cancel' = false,
    ci_group' = "",
    ci_cancel' = false,
    ci_queue_running_before' = 0,
    ci_queue_pending_before' = 0,
    ci_queue_incoming' = 0,
    ci_queue_running_after' = 0,
    ci_queue_pending_after' = 0,
    ci_queue_replaced' = 0,
    ci_syn_suppression' = false,
    ci_syn_base_named' = false,
    ci_syn_base_plan' = "",
    ci_syn_verdict' = "",
    ci_syn_passes' = false,
    ci_elapsed' = 0,
    ci_timeout_mins' = 0,
    ci_exceeds_margin' = false,
  }

  action keepCheckout = all {
    checkout_parents' = checkout_parents,
    checkout_first_parents' = checkout_first_parents,
    checkout_main_first_parents' = checkout_main_first_parents,
    checkout_actual_base' = checkout_actual_base,
    checkout_base' = checkout_base,
    checkout_head' = checkout_head,
    checkout_commit' = checkout_commit,
    checkout_base_ref' = checkout_base_ref,
    checkout_written_base' = checkout_written_base,
    test_merge_ok' = test_merge_ok,
    group_head_ok' = group_head_ok,
    group_first_parent_ok' = group_first_parent_ok,
  }

  action keepLean = all {
    lean_event' = lean_event,
    lean_source' = lean_source,
    lean_base_named' = lean_base_named,
    lean_base_is_commit' = lean_base_is_commit,
    lean_relevant' = lean_relevant,
    lean_run' = lean_run,
    lean_reason' = lean_reason,
  }

  action keepCiCheck = all {
    ci_workflow_is_ci' = ci_workflow_is_ci,
    ci_event' = ci_event,
    ci_ref_is_main' = ci_ref_is_main,
    ci_action' = ci_action,
    ci_attempt' = ci_attempt,
    ci_main_pr_group' = ci_main_pr_group,
    ci_main_pr_cancel' = ci_main_pr_cancel,
    ci_group' = ci_group,
    ci_cancel' = ci_cancel,
    ci_queue_running_before' = ci_queue_running_before,
    ci_queue_pending_before' = ci_queue_pending_before,
    ci_queue_incoming' = ci_queue_incoming,
    ci_queue_running_after' = ci_queue_running_after,
    ci_queue_pending_after' = ci_queue_pending_after,
    ci_queue_replaced' = ci_queue_replaced,
    ci_syn_suppression' = ci_syn_suppression,
    ci_syn_base_named' = ci_syn_base_named,
    ci_syn_base_plan' = ci_syn_base_plan,
    ci_syn_verdict' = ci_syn_verdict,
    ci_syn_passes' = ci_syn_passes,
    ci_elapsed' = ci_elapsed,
    ci_timeout_mins' = ci_timeout_mins,
    ci_exceeds_margin' = ci_exceeds_margin,
  }

  action checkCheckout = {
    nondet header = HEADERS.keys().oneOf()
    nondet first_parents = FIRST_PARENT_CHAINS.oneOf()
    nondet main_first_parents = FIRST_PARENT_CHAINS.oneOf()
    nondet base = SHAS.oneOf()
    nondet head_sha = SHAS.oneOf()
    nondet actual_base = SHAS.oneOf()
    nondet commit = SHAS.oneOf()
    nondet base_ref = BASE_REFS.oneOf()
    val ok = testMerge(HEADERS.get(header), base, head_sha, actual_base, first_parents, main_first_parents)
    all {
      checkout_parents' = HEADERS.get(header),
      checkout_first_parents' = first_parents,
      checkout_main_first_parents' = main_first_parents,
      checkout_actual_base' = actual_base,
      checkout_base' = base,
      checkout_head' = head_sha,
      checkout_commit' = commit,
      checkout_base_ref' = base_ref,
      checkout_written_base' = writtenBase(base_ref, base, actual_base, ok),
      test_merge_ok' = ok,
      group_head_ok' = (head_sha != "" and commit == head_sha),
      group_first_parent_ok' = groupFirstParent(commit, base, head_sha, first_parents),
      keepLean,
      keepCiCheck,
    }
  }

  // checkCheckout は値を別々に引くので、PR のテストマージを認める組にほとんど当たらない。
  // この手は xtask と同じつながりで引く。第 1 親は第 1 親鎖の先頭で、見出しの最初の親もそれと同じ。
  // main が進んだ直後に認める組（#108）と、head の違い、逆行、base から分かれた枝で認めない組に当たる。
  action checkTestMerge = {
    nondet first_parents = TEST_MERGE_CHAINS.oneOf()
    nondet main_first_parents = MAIN_CHAINS.oneOf()
    nondet actual_base = Set(first_parents[0]).oneOf()
    nondet header = HEADERS.keys().filter(h => HEADERS.get(h).length() > 0 and HEADERS.get(h)[0] == actual_base).oneOf()
    nondet base = Set("B", "N").oneOf()
    nondet head_sha = Set("H", "X").oneOf()
    nondet commit = SHAS.oneOf()
    nondet base_ref = BASE_REFS.oneOf()
    val ok = testMerge(HEADERS.get(header), base, head_sha, actual_base, first_parents, main_first_parents)
    all {
      checkout_parents' = HEADERS.get(header),
      checkout_first_parents' = first_parents,
      checkout_main_first_parents' = main_first_parents,
      checkout_actual_base' = actual_base,
      checkout_base' = base,
      checkout_head' = head_sha,
      checkout_commit' = commit,
      checkout_base_ref' = base_ref,
      checkout_written_base' = writtenBase(base_ref, base, actual_base, ok),
      test_merge_ok' = ok,
      group_head_ok' = (head_sha != "" and commit == head_sha),
      group_first_parent_ok' = groupFirstParent(commit, base, head_sha, first_parents),
      keepLean,
      keepCiCheck,
    }
  }

  action decideLean = {
    nondet event = CI_EVENTS.oneOf()
    nondet base = BASES.keys().oneOf()
    nondet base_is_commit = Set(true, false).oneOf()
    nondet changed = CHANGE_SETS.oneOf()
    // base を持たないイベントでは、選んだ base は空になる。
    val chosen = if (baseSource(event) == "None") "" else base
    val result = leanDecision(chosen, base_is_commit, changed)
    all {
      lean_event' = event,
      lean_source' = baseSource(event),
      lean_base_named' = BASES.get(chosen),
      lean_base_is_commit' = base_is_commit,
      lean_relevant' = changed.exists(path => leanRelevant(path)),
      lean_run' = result._1,
      lean_reason' = result._2,
      keepCheckout,
      keepCiCheck,
    }
  }

  action decideCiCheck = {
    nondet workflow_is_ci = Set(true, false).oneOf()
    nondet event = CI_CHECK_EVENTS.oneOf()
    nondet ref_is_main = Set(true, false).oneOf()
    nondet event_action = CI_CHECK_ACTIONS.oneOf()
    nondet attempt = CI_CHECK_ATTEMPTS.oneOf()
    nondet running_before = CI_CHECK_QUEUE_RUNS.oneOf()
    nondet pending_before = CI_CHECK_QUEUE_RUNS.oneOf()
    nondet incoming = CI_CHECK_INCOMING.oneOf()
    nondet has_suppression = Set(true, false).oneOf()
    nondet base_named = Set(true, false).oneOf()
    nondet base_commit_exists = Set(true, false).oneOf()
    nondet base_script_exists = Set(true, false).oneOf()
    nondet base_violations = Set(0, 1).oneOf()
    nondet head_violations = Set(0, 1).oneOf()
    nondet elapsed = CI_CHECK_ELAPSED.oneOf()
    nondet timeout_mins = CI_CHECK_TIMEOUTS.oneOf()
    val plan = synCheckBasePlan(event, base_named)
    val verdict = synCheckGuardVerdict(
      has_suppression, plan, base_commit_exists, base_script_exists, base_violations, head_violations,
    )
    all {
      ci_workflow_is_ci' = workflow_is_ci,
      ci_event' = event,
      ci_ref_is_main' = ref_is_main,
      ci_action' = event_action,
      ci_attempt' = attempt,
      ci_main_pr_group' = mainPrCiGroup(event, attempt),
      ci_main_pr_cancel' = mainPrCiCancel(event, event_action),
      ci_group' = ciGroup(workflow_is_ci, event, ref_is_main, attempt),
      ci_cancel' = ciCancel(workflow_is_ci, event, event_action),
      ci_queue_running_before' = running_before,
      ci_queue_pending_before' = pending_before,
      ci_queue_incoming' = incoming,
      ci_queue_running_after' = pushMainRunningAfter(running_before, incoming),
      ci_queue_pending_after' = pushMainPendingAfter(running_before, incoming),
      ci_queue_replaced' = pushMainReplacedAfter(running_before, pending_before),
      ci_syn_suppression' = has_suppression,
      ci_syn_base_named' = base_named,
      ci_syn_base_plan' = plan,
      ci_syn_verdict' = verdict,
      ci_syn_passes' = synCheckPasses(verdict),
      ci_elapsed' = elapsed,
      ci_timeout_mins' = timeout_mins,
      ci_exceeds_margin' = timeMarginExceeded(elapsed, timeout_mins),
      keepCheckout,
      keepLean,
    }
  }

  action step = any { checkCheckout, checkTestMerge, decideLean, decideCiCheck }

  // ---------- 不変条件 ----------

  // main への PR で書く base は、test_merge が確かめたテストマージの第 1 親だけ。main の上にあり、イベントの base 以降にある。
  // イベントの base より前の main と比べて、main の前進分をこの PR の変更と取り違えることがない（#173）。
  val writtenBaseIntoMainIsVerifiedFirstParent =
    (checkout_base_ref == "main" and checkout_written_base != "") implies
      (test_merge_ok and checkout_written_base == checkout_actual_base and
        containsSha(checkout_main_first_parents, checkout_written_base) and
        containsSha(checkout_first_parents, checkout_base))

  // 確かめたテストマージでは必ず第 1 親を書く。書かないことに退化していない。
  val verifiedTestMergeWritesItsFirstParent =
    (checkout_base_ref == "main" and test_merge_ok) implies checkout_written_base == checkout_actual_base

  // ほかの枝への PR では、テストマージを確かめずにイベントの base を書く。
  val otherBranchWritesEventBase =
    (checkout_base_ref != "" and checkout_base_ref != "main") implies checkout_written_base == checkout_base

  // CI の checkout を PR のテストマージと認めるのは、head と第 1 親が空でなく、親がちょうど第 1 親、head の順のときだけ。
  // head が違うもの、親が 1 つや 3 つのものを認めない。
  val testMergeNeedsActualBaseThenHead =
    test_merge_ok implies (checkout_head != "" and checkout_actual_base != "" and
      checkout_parents == [checkout_actual_base, checkout_head])

  // 認めるのは、イベントの base が空でなく、第 1 親から始まる第 1 親鎖に含まれるときだけ。
  // base より前の main に重ねたもの（逆行）と、base を通らない枝に重ねたものを認めない。
  val testMergeNeedsEventBaseInFirstParentChain =
    test_merge_ok implies (checkout_base != "" and checkout_first_parents.length() > 0 and
      checkout_first_parents[0] == checkout_actual_base and containsSha(checkout_first_parents, checkout_base))

  // 認めるのは、第 1 親が main の第 1 親鎖に含まれるときだけ。base から分かれた別の枝に重ねたものを認めない。
  val testMergeNeedsActualBaseOnMain =
    test_merge_ok implies containsSha(checkout_main_first_parents, checkout_actual_base)

  // 上の条件がそろえば、main が base から進んでいても認める（#108）。判定が「認めない」に退化していない。
  val matchingTestMergePasses =
    (checkout_base != "" and checkout_head != "" and checkout_actual_base != "" and
      checkout_parents == [checkout_actual_base, checkout_head] and
      checkout_first_parents.length() > 0 and checkout_first_parents[0] == checkout_actual_base and
      containsSha(checkout_first_parents, checkout_base) and
      containsSha(checkout_main_first_parents, checkout_actual_base))
      implies test_merge_ok

  // マージキューの checkout を認めるのは、head が空でなく、checkout が head と同じときだけ。
  val groupHeadNeedsSameCommit = group_head_ok iff (checkout_head != "" and checkout_commit == checkout_head)

  // マージキューの第 1 親検証は、base と head が空でなく、checkout が head と一致し、かつ base が第 1 親鎖に含まれるときだけ通す。
  val groupFirstParentNeedsBaseInChain =
    group_first_parent_ok iff
      (checkout_base != "" and checkout_head != "" and checkout_commit == checkout_head and
        checkout_first_parents.indices().exists(i => checkout_first_parents[i] == checkout_base))

  // 比べられる base が無ければ Lean の検査を走らせる。
  val leanNoBaseRuns = (lean_reason != "" and not(lean_base_named and lean_base_is_commit)) implies lean_run

  // pull_request、merge_group、push のほかは base が無いので走らせる。
  val leanOtherEventsRun = (lean_reason != "" and lean_source == "None") implies lean_run

  // 飛ばすのは、関係するファイルが1つも変わっていないときだけ。
  val leanSkipNeedsNoRelevantChange = not(lean_run) implies not(lean_relevant)

  // 比べられる base があり、関係するファイルが変わっていなければ飛ばす。判定が「いつも走らせる」に退化していない。
  val leanUnchangedSkips =
    (lean_reason != "" and lean_base_named and lean_base_is_commit and not(lean_relevant)) implies not(lean_run)

  // main-pr-ci.yml: merge_group は必ず専用グループに分離され、決して cancel-in-progress にならない。
  val mainPrCiMergeGroupNeverCancels =
    (ci_main_pr_group != "" and ci_event == "merge_group") implies
      (ci_main_pr_group == "MainPrCiMergeGroup" and not(ci_main_pr_cancel))

  // main-pr-ci.yml: cancel-in-progress は pull_request かつ synchronize のときだけ真。
  val mainPrCiCancelOnlyOnPrSynchronize =
    ci_main_pr_group != "" implies (ci_main_pr_cancel iff (ci_event == "pull_request" and ci_action == "synchronize"))

  // ci.yml: 他ワークフロー（workflow_call）からの呼び出しは常に孤立し、キャンセルも干渉もしない。
  val ciWorkflowCallNeverInterferes =
    (ci_group != "" and not(ci_workflow_is_ci)) implies (ci_group == "CiIsolatedRun" and not(ci_cancel))

  // ci.yml push: main（1-running + 1-pending）: 実行中の先頭 1 本は新しい push で決してキャンセルされず、最新が pending に入る。
  val ciPushMainNeverCancelsRunning =
    (ci_queue_running_before > 0 and ci_queue_incoming > 0) implies
      (ci_queue_running_after == ci_queue_running_before and ci_queue_pending_after == ci_queue_incoming)

  // ci.yml push: main（1-running + 1-pending）: 3 本目以降の push では中間の pending が置換され replaced が 1 増える。
  val ciPushMainReplacesPendingOnThirdPush =
    (ci_queue_running_before > 0 and ci_queue_pending_before > 0 and ci_queue_incoming > 0) implies
      (ci_queue_replaced == 1)

  // syn-check-guard: 抑制コメントがある場合は無条件で SuppressionForbidden で失敗する。
  val synCheckSuppressionAlwaysFails =
    (ci_syn_verdict != "" and ci_syn_suppression) implies
      (ci_syn_verdict == "SuppressionForbidden" and not(ci_syn_passes))

  // syn-check-guard: pull_request / merge_group で base が欠落（base_named = false）した場合は、選択された plan に関わらず Fail Closed で通さない。
  val synCheckPrAndMergeGroupRequireBase =
    (ci_syn_verdict != "" and not(ci_syn_suppression) and (ci_event == "pull_request" or ci_event == "merge_group") and
      not(ci_syn_base_named)) implies not(ci_syn_passes)

  // 80% タイムアウト枠マージン警告: timeout > 0 のとき、経過秒数が 80%（timeout * 48 秒）を厳密に超えた場合だけ警告する。
  val timeMarginExceedsOnlyAboveEightyPercent =
    ci_timeout_mins > 0 implies (ci_exceeds_margin iff (ci_elapsed * 5 > ci_timeout_mins * 60 * 4))

  // decide_syn_check_base: pull_request では base が有効なら ComparePullRequest、欠落時は Fail Closed で MissingBase。
  val synCheckBasePullRequestRequiresCommit =
    (ci_syn_base_plan != "" and ci_event == "pull_request") implies
      (if (ci_syn_base_named) ci_syn_base_plan == "ComparePullRequest" else ci_syn_base_plan == "MissingBase")

  // decide_syn_check_base: merge_group では base が有効なら CompareMergeGroup、欠落時は Fail Closed で MissingBase。
  val synCheckBaseMergeGroupRequiresCommit =
    (ci_syn_base_plan != "" and ci_event == "merge_group") implies
      (if (ci_syn_base_named) ci_syn_base_plan == "CompareMergeGroup" else ci_syn_base_plan == "MissingBase")

  // decide_syn_check_base: push では before が有効なら ComparePushBefore、空または全ゼロなら SkipBaseDiff。
  val synCheckBasePushSkipsOnZeroBefore =
    (ci_syn_base_plan != "" and ci_event == "push") implies
      (if (ci_syn_base_named) ci_syn_base_plan == "ComparePushBefore" else ci_syn_base_plan == "SkipBaseDiff")

  // decide_syn_check_base: workflow_dispatch では dispatch_base が有効なら CompareDispatchBase、空または全ゼロなら SkipBaseDiff。
  val synCheckBaseDispatchSkipsOnEmpty =
    (ci_syn_base_plan != "" and ci_event == "workflow_dispatch") implies
      (if (ci_syn_base_named) ci_syn_base_plan == "CompareDispatchBase" else ci_syn_base_plan == "SkipBaseDiff")

  val workflowCiInvariant = and {
    writtenBaseIntoMainIsVerifiedFirstParent,
    verifiedTestMergeWritesItsFirstParent,
    otherBranchWritesEventBase,
    testMergeNeedsActualBaseThenHead,
    testMergeNeedsEventBaseInFirstParentChain,
    testMergeNeedsActualBaseOnMain,
    matchingTestMergePasses,
    groupHeadNeedsSameCommit,
    groupFirstParentNeedsBaseInChain,
    leanNoBaseRuns,
    leanOtherEventsRun,
    leanSkipNeedsNoRelevantChange,
    leanUnchangedSkips,
    mainPrCiMergeGroupNeverCancels,
    mainPrCiCancelOnlyOnPrSynchronize,
    ciWorkflowCallNeverInterferes,
    ciPushMainNeverCancelsRunning,
    ciPushMainReplacesPendingOnThirdPush,
    synCheckSuppressionAlwaysFails,
    synCheckPrAndMergeGroupRequireBase,
    timeMarginExceedsOnlyAboveEightyPercent,
    synCheckBasePullRequestRequiresCommit,
    synCheckBaseMergeGroupRequiresCommit,
    synCheckBasePushSkipsOnZeroBefore,
    synCheckBaseDispatchSkipsOnEmpty,
  }
}
