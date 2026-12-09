// GitHub Actions の workflow の判断の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/workflow、MBT の driver は
// crates/fraktory-tool-decision/tests/workflow_mbt.rs、Lean の証明は
// verification/lean/FraktoryVerification/Tooling/Workflow.lean にある。
// 原典は #83 で xtask に移す前の scripts/test-workflow-triggers.mjs と .github/workflows（main の 20ceb35）。
//
// - イベントで workflow の run とジョブができるか（test-workflow-triggers.mjs の subscribed、outcome、evaluate）
// - CI の checkout が、イベントの名指すコミットか（ci.yml の Verify pull request test merge parents と
//   Verify merge group head）
// - CI で Lean の検査を走らせるか（ci.yml の Detect changes to the verified code and tools）
// - 必須の検査 Fraktory CI Gate を通すか（main-pr-ci.yml の Require CI success）
// - マージキューの ref から PR の番号を読むことと、Check unresolved comments の state
//   （review-thread-resolution.yml の Parse PR number from the merge group ref と Publish Check unresolved comments）
//
// Quint は文字列を等しいかしか比べられないので、文字列は綴りから答えへの表で持つ（gate.qnt と同じ仕組み）。
// if: の式は、xtask が読んで葉に値を入れた節の並び（Rust の workflow::trigger::Node）で持つ。
module workflow {
  // ---------- イベントで run とジョブができるか ----------

  // 式の値。kind は undefined、null、bool、number、text、object。id は bool の 0 と 1、数、文字列と物の番号。
  // 文字列の番号は、英字の大小を無視して等しい文字列に同じ番号を、空の文字列に 0 を振る。
  type Val = { kind: str, id: int }

  pure val UNDEFINED: Val = { kind: "undefined", id: 0 }
  pure val NULL: Val = { kind: "null", id: 0 }
  pure def boolean(b: bool): Val = { kind: "bool", id: if (b) 1 else 0 }

  // 式の節。op は leaf（値）、slot（葉の差し込み口。left が番号）、not、and、or、eq、ne。子は前の節の添字。
  type Node = { op: str, leaf: Val, left: int, right: int }

  pure def leaf(v: Val): Node = { op: "leaf", leaf: v, left: 0, right: 0 }
  pure def slot(k: int): Node = { op: "slot", leaf: UNDEFINED, left: k, right: 0 }
  pure def unary(op: str, child: int): Node = { op: op, leaf: UNDEFINED, left: child, right: 0 }
  pure def binary(op: str, l: int, r: int): Node = { op: op, leaf: UNDEFINED, left: l, right: r }

  // mjs の truthy。undefined、null、false、0、空の文字列のほかは真。
  pure def truthy(v: Val): bool =
    not(v.kind == "undefined" or v.kind == "null" or (v.kind == "bool" and v.id == 0) or
      (v.kind == "number" and v.id == 0) or (v.kind == "text" and v.id == 0))

  // mjs の looseEqual。文字列は大小を無視して比べ（番号が同じ）、ほかは同じ種類で同じ中身のときだけ等しい。
  pure def same(a: Val, b: Val): bool = a.kind == b.kind and a.id == b.id

  pure val CAPACITY = 64

  pure def childrenBefore(n: Node, i: int): bool =
    if (n.op == "leaf") true
    else if (n.op == "not") n.left >= 0 and n.left < i
    else n.left >= 0 and n.left < i and n.right >= 0 and n.right < i

  pure def ordered(nodes: List[Node]): bool = nodes.indices().forall(i => childrenBefore(nodes[i], i))

  pure def valid(nodes: List[Node]): bool = nodes.length() <= CAPACITY and ordered(nodes)

  pure def at(vals: List[Val], c: int, i: int): Val = if (c >= 0 and c < i and c < vals.length()) vals[c] else UNDEFINED

  pure def valueOf(n: Node, vals: List[Val], i: int): Val =
    if (n.op == "leaf") n.leaf
    else if (n.op == "not") boolean(not(truthy(at(vals, n.left, i))))
    else if (n.op == "and") (if (truthy(at(vals, n.left, i))) at(vals, n.right, i) else at(vals, n.left, i))
    else if (n.op == "or") (if (truthy(at(vals, n.left, i))) at(vals, n.left, i) else at(vals, n.right, i))
    else if (n.op == "eq") boolean(same(at(vals, n.left, i), at(vals, n.right, i)))
    else boolean(not(same(at(vals, n.left, i), at(vals, n.right, i))))

  // 節の値を前から順に求める。並びが正しくなければ空の列。
  pure def evaluate(nodes: List[Node]): List[Val] =
    if (valid(nodes)) nodes.foldl([], (vals, n) => vals.append(valueOf(n, vals, vals.length())))
    else []

  // 型の一覧（types: や branches:）。listed が false なら書いていない。
  type NameList = { listed: bool, names: List[int] }
  // イベントの action や PR の base。present が false なら無い。
  type Name = { present: bool, id: int }

  pure def admits(list: NameList, name: Name): bool =
    not(list.listed) or (name.present and list.names.indices().exists(i => list.names[i] == name.id))

  // mjs の subscribed。
  pure def subscribed(listed: bool, types: NameList, eventAction: Name, branches: NameList, base: Name): bool =
    listed and admits(types, eventAction) and admits(branches, base)

  // mjs の outcome。結果は Rust の workflow::trigger::Outcome の名前。式が並びとして正しくないか、入口が節に無ければ Invalid。
  pure def outcome(isSubscribed: bool, nodes: List[Node], entries: List[int]): str =
    if (not(isSubscribed)) "NoRun"
    else if (not(valid(nodes)) or entries.indices().exists(i => entries[i] < 0 or entries[i] >= nodes.length())) "Invalid"
    else {
      val vals = evaluate(nodes)
      if (entries.indices().exists(i => truthy(vals[entries[i]]))) "Evaluated" else "Skipped"
    }

  // 葉の値の候補。文字列の 1 と 2 は別の文字列、物の 1 と 2 は別の物。
  pure val VALUES: Set[Val] = Set(
    UNDEFINED, NULL, boolean(false), boolean(true), { kind: "number", id: 0 }, { kind: "number", id: 42 },
    { kind: "text", id: 0 }, { kind: "text", id: 1 }, { kind: "text", id: 2 }, { kind: "object", id: 1 },
    { kind: "object", id: 2 },
  )

  // 式の形。葉は差し込み口で、手が選んだ値を入れる。最後から2つ目は並びとして正しくなく、最後は入口のジョブが無い。
  pure val SHAPES: Set[List[Node]] = Set(
    [slot(0)],
    [slot(0), unary("not", 0)],
    [slot(0), slot(1), binary("and", 0, 1)],
    [slot(0), slot(1), binary("or", 0, 1)],
    [slot(0), slot(1), binary("eq", 0, 1)],
    [slot(0), slot(1), binary("ne", 0, 1)],
    // !(a == b && c) と、a != b || c
    [slot(0), slot(1), slot(2), binary("eq", 0, 1), binary("and", 3, 2), unary("not", 4)],
    [slot(0), slot(1), binary("ne", 0, 1), slot(2), binary("or", 2, 3)],
    // 同じ節を2つの親が読む
    [slot(0), unary("not", 0), binary("and", 0, 1), binary("or", 1, 2)],
    [slot(0), binary("and", 0, 1)],
    [],
  )

  pure def fill(shape: List[Node], v0: Val, v1: Val, v2: Val): List[Node] =
    shape.foldl([], (nodes, n) => nodes.append(
      if (n.op != "slot") n
      else { op: "leaf", leaf: if (n.left == 0) v0 else if (n.left == 1) v1 else v2, left: 0, right: 0 }
    ))

  // 入口の候補。式の最後の節、最初の節と最後の節、入口なし、節に無い入口。
  pure val ENTRY_KINDS: Set[str] = Set("last", "first-and-last", "none", "outside")

  pure def entriesOf(kind: str, len: int): List[int] =
    if (kind == "last") [len - 1]
    else if (kind == "first-and-last") [0, len - 1]
    else if (kind == "none") []
    else [len]

  pure val NAME_IDS: Set[int] = Set(1, 2, 3)
  pure val NAME_LISTS: Set[NameList] = Set(
    { listed: false, names: [] },
    { listed: true, names: [] },
    { listed: true, names: [1] },
    { listed: true, names: [2, 3] },
    { listed: true, names: [1, 2, 3] },
  )
  pure val NAMES: Set[Name] = Set({ present: false, id: 0 }, { present: true, id: 1 }, { present: true, id: 2 })

  // 直前に流したイベントの入力（照合しない）と結果。まだ流していなければ trigger_outcome は ""。
  var trigger_nodes: List[Node]
  var trigger_entries: List[int]
  var trigger_listed: bool
  var trigger_types: NameList
  var trigger_action: Name
  var trigger_branches: NameList
  var trigger_base: Name
  var trigger_subscribed: bool
  var trigger_values: List[Val]
  var trigger_outcome: str

  // ---------- Review Thread Resolution の購読の決まり ----------

  // review-thread-resolution.yml の on: と入口のジョブの if: を、この表の文字列の番号で写したもの。
  // xtask の workflow-triggers は、同じ決まりを本物の review-thread-resolution.yml で同じイベントの全組について確かめる。
  pure val STR: str -> int = Map(
    "pull_request" -> 11, "pull_request_review" -> 12, "pull_request_review_comment" -> 13, "issue_comment" -> 14,
    "merge_group" -> 15, "schedule" -> 16, "workflow_dispatch" -> 17,
    "opened" -> 21, "synchronize" -> 22, "reopened" -> 23, "edited" -> 24, "ready_for_review" -> 25,
    "submitted" -> 26, "dismissed" -> 27, "created" -> 28, "deleted" -> 29, "checks_requested" -> 30,
    "main" -> 41, "feature" -> 42,
  )
  pure def text(s: str): Val = { kind: "text", id: STR.get(s) }

  pure val RTR_EVENTS: Set[str] = Set(
    "pull_request", "pull_request_review", "pull_request_review_comment", "issue_comment", "merge_group", "schedule",
    "workflow_dispatch",
  )
  pure val RTR_ACTIONS: Set[str] = Set(
    "", "opened", "synchronize", "reopened", "edited", "ready_for_review", "submitted", "dismissed", "created",
    "deleted", "checks_requested",
  )
  // changes の形。none は changes が無い、other は base の無い changes、base は base のある changes。
  pure val CHANGES: Set[str] = Set("none", "other", "base")

  // on: の購読。イベントの名前 -> (types:, branches:)。
  pure val RTR_ON: str -> (NameList, NameList) = Map(
    "pull_request" -> (
      { listed: true, names: [STR.get("opened"), STR.get("synchronize"), STR.get("reopened"), STR.get("edited")] },
      { listed: true, names: [STR.get("main")] }
    ),
    "pull_request_review" -> (
      { listed: true, names: [STR.get("submitted"), STR.get("edited"), STR.get("dismissed")] },
      { listed: false, names: [] }
    ),
    "merge_group" -> ({ listed: true, names: [STR.get("checks_requested")] }, { listed: false, names: [] }),
    "schedule" -> ({ listed: false, names: [] }, { listed: false, names: [] }),
    "workflow_dispatch" -> ({ listed: false, names: [] }, { listed: false, names: [] }),
  )

  // 入口のジョブの if:。葉の値はイベントから読む。
  // refresh: github.event_name != 'merge_group' && (github.event_name != 'pull_request'
  //   || github.event.action != 'edited' || github.event.changes.base)
  // merge-group-pr: github.event_name == 'merge_group'
  pure def rtrIf(eventName: str, eventAction: str, changes: str): List[Node] = {
    val name = text(eventName)
    val act = if (eventAction == "") UNDEFINED else text(eventAction)
    // changes が無ければ github.event.changes は undefined で、その .base は null。changes に base が無ければ undefined。
    val base = if (changes == "none") NULL else if (changes == "other") UNDEFINED else { kind: "object", id: 1 }
    [
      leaf(name), leaf(text("merge_group")), binary("ne", 0, 1),
      leaf(name), leaf(text("pull_request")), binary("ne", 3, 4),
      leaf(act), leaf(text("edited")), binary("ne", 6, 7),
      binary("or", 5, 8), leaf(base), binary("or", 9, 10),
      binary("and", 2, 11),
      leaf(name), leaf(text("merge_group")), binary("eq", 13, 14),
    ]
  }
  pure val RTR_ENTRIES: List[int] = [12, 15]

  pure def rtrOutcome(eventName: str, eventAction: str, baseRef: str, changes: str): str = {
    val listed = RTR_ON.keys().contains(eventName)
    val filters = if (listed) RTR_ON.get(eventName) else ({ listed: false, names: [] }, { listed: false, names: [] })
    val act = if (eventAction == "") { present: false, id: 0 } else { present: true, id: STR.get(eventAction) }
    // pull_request のほかに base の付いた PR は無い。
    val base = if (eventName == "pull_request") { present: true, id: STR.get(baseRef) } else { present: false, id: 0 }
    outcome(subscribed(listed, filters._1, act, filters._2, base), rtrIf(eventName, eventAction, changes), RTR_ENTRIES)
  }

  var rtr_event: str
  var rtr_action: str
  var rtr_base: str
  var rtr_changes: str
  var rtr_outcome: str

  // ---------- CI の checkout ----------

  // コミットの見出しの行の並び -> awk が読む親（空の行より前の parent の行の2つ目の欄）。
  pure val HEADERS: List[str] -> List[str] = Map(
    ["tree T", "parent B", "parent H", "author A", "", "message"] -> ["B", "H"],
    ["tree T", "parent H", "parent B", "", "message"] -> ["H", "B"],
    ["tree T", "parent B", "author A", ""] -> ["B"],
    ["tree T", "parent B", "parent H", "parent X", ""] -> ["B", "H", "X"],
    ["tree T", "", "parent B", "parent H"] -> [],
    ["tree T", "parent  B", "parent H  ", ""] -> ["B", "H"],
    ["parent B", "parent H"] -> ["B", "H"],
    ["parent B H", "parent H"] -> ["B", "H"],
    ["parentB", "parent H"] -> ["H"],
    [] -> [],
  )
  pure val SHAS: Set[str] = Set("", "B", "H", "X")
  pure val FIRST_PARENT_CHAINS: Set[List[str]] = Set([], ["B"], ["X", "B"], ["X", "H"], ["Bextra"])

  // ci.yml の Verify pull request test merge parents。
  pure def testMerge(parents: List[str], base: str, headSha: str): bool =
    base != "" and headSha != "" and parents == [base, headSha]

  // ci.yml の Verify merge group head（第 1 親鎖検証つき）。
  pure def groupFirstParent(commit: str, base: str, headSha: str, firstParents: List[str]): bool =
    base != "" and headSha != "" and commit == headSha and
      firstParents.indices().exists(i => firstParents[i] == base)

  var checkout_parents: List[str]
  var checkout_first_parents: List[str]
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

  // ---------- CI で Veil 全状態検査（標本の定数と到達状態の範囲）を走らせるか ----------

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

  var veil_event: str
  var veil_source: str
  var veil_base_named: bool
  var veil_base_is_commit: bool
  var veil_relevant: bool
  var veil_run: bool
  var veil_reason: str

  // ---------- Fraktory CI Gate ----------

  pure val RESULTS: Set[str] = Set("success", "failure", "cancelled", "skipped", "")
  pure val GATE_EVENTS: Set[str] = Set("pull_request", "merge_group")

  // main-pr-ci.yml の Require CI success。
  // pull_request では 7 件（workflow, check, quint, veil, aislop, lean, qnt-mutants）すべて success が必須。
  // merge_group では qnt-mutants ジョブを起動しないため、7 番目（添字 6）に限り success または空文字を許容し、
  // skipped・failure・cancelled は両イベントで拒否する。
  pure def gatePasses(event: str, results: List[str]): bool =
    results.length() == 7 and results.indices().forall(i =>
      if (i == 6 and event == "merge_group") results[i] == "success" or results[i] == ""
      else results[i] == "success"
    )

  var gate_event: str
  var gate_results: List[str]
  var gate_passes: bool

  // ---------- マージキューの PR ----------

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

  // ---------- ci.yml / main-pr-ci.yml の Wave 6 強化（#148） ----------
  //
  // - main-pr-ci.yml の merge_group concurrency（head_sha + run_attempt 分離・cancel-in-progress は PR synchronize 限定）
  // - ci.yml の push: main 直列化（ci-push-main・workflow_call 非干渉・GitHub Actions 1-running + 1-pending 仕様）
  // - ci.yml の workflow_dispatch inputs.jobs 選択実行（lean-only・workflow_call 非干渉）
  // - syn-check 抑制コメント禁止＋4 イベント base SHA 解決
  // - 80% タイムアウト枠マージン警告

  pure val CI_CHECK_EVENTS: Set[str] = Set("pull_request", "merge_group", "push", "workflow_dispatch")
  pure val CI_CHECK_ACTIONS: Set[str] = Set("", "opened", "synchronize", "reopened", "checks_requested")
  pure val CI_CHECK_ATTEMPTS: Set[int] = Set(1, 2)
  pure val CI_CHECK_JOBS: Set[str] = Set("Check", "Quint", "Veil", "Aislop", "Lean", "QntMutants")
  pure val CI_CHECK_DISPATCH_FILTERS: Set[str] = Set("all", "check", "quint", "veil", "aislop", "lean", "qnt-mutants", "unknown")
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
  var ci_job: str
  var ci_lean_only: bool
  var ci_dispatch_filter: str
  var ci_job_runs: bool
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
    trigger_nodes' = [],
    trigger_entries' = [],
    trigger_listed' = false,
    trigger_types' = { listed: false, names: [] },
    trigger_action' = { present: false, id: 0 },
    trigger_branches' = { listed: false, names: [] },
    trigger_base' = { present: false, id: 0 },
    trigger_subscribed' = false,
    trigger_values' = [],
    trigger_outcome' = "",
    rtr_event' = "",
    rtr_action' = "",
    rtr_base' = "main",
    rtr_changes' = "none",
    rtr_outcome' = "",
    checkout_parents' = [],
    checkout_first_parents' = [],
    checkout_base' = "",
    checkout_head' = "",
    checkout_commit' = "",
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
    ci_job' = "",
    ci_lean_only' = false,
    ci_dispatch_filter' = "",
    ci_job_runs' = false,
    ci_syn_suppression' = false,
    ci_syn_base_named' = false,
    ci_syn_base_plan' = "",
    ci_syn_verdict' = "",
    ci_syn_passes' = false,
    ci_elapsed' = 0,
    ci_timeout_mins' = 0,
    ci_exceeds_margin' = false,
  }

  action keepTrigger = all {
    trigger_nodes' = trigger_nodes,
    trigger_entries' = trigger_entries,
    trigger_listed' = trigger_listed,
    trigger_types' = trigger_types,
    trigger_action' = trigger_action,
    trigger_branches' = trigger_branches,
    trigger_base' = trigger_base,
    trigger_subscribed' = trigger_subscribed,
    trigger_values' = trigger_values,
    trigger_outcome' = trigger_outcome,
  }
  action keepRtr = all {
    rtr_event' = rtr_event,
    rtr_action' = rtr_action,
    rtr_base' = rtr_base,
    rtr_changes' = rtr_changes,
    rtr_outcome' = rtr_outcome,
  }
  action keepCheckout = all {
    checkout_parents' = checkout_parents,
    checkout_first_parents' = checkout_first_parents,
    checkout_base' = checkout_base,
    checkout_head' = checkout_head,
    checkout_commit' = checkout_commit,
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
  action keepVeil = all {
    veil_event' = veil_event,
    veil_source' = veil_source,
    veil_base_named' = veil_base_named,
    veil_base_is_commit' = veil_base_is_commit,
    veil_relevant' = veil_relevant,
    veil_run' = veil_run,
    veil_reason' = veil_reason,
  }
  action keepGate = all { gate_event' = gate_event, gate_results' = gate_results, gate_passes' = gate_passes }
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
    ci_job' = ci_job,
    ci_lean_only' = ci_lean_only,
    ci_dispatch_filter' = ci_dispatch_filter,
    ci_job_runs' = ci_job_runs,
    ci_syn_suppression' = ci_syn_suppression,
    ci_syn_base_named' = ci_syn_base_named,
    ci_syn_base_plan' = ci_syn_base_plan,
    ci_syn_verdict' = ci_syn_verdict,
    ci_syn_passes' = ci_syn_passes,
    ci_elapsed' = ci_elapsed,
    ci_timeout_mins' = ci_timeout_mins,
    ci_exceeds_margin' = ci_exceeds_margin,
  }

  // イベントを1つ流す。式の形と葉の値、入口、購読を選ぶ。
  action fireTrigger = {
    nondet shape = SHAPES.oneOf()
    nondet v0 = VALUES.oneOf()
    nondet v1 = VALUES.oneOf()
    nondet v2 = VALUES.oneOf()
    nondet entry_kind = ENTRY_KINDS.oneOf()
    nondet listed = Set(true, false).oneOf()
    nondet types = NAME_LISTS.oneOf()
    nondet event_action = NAMES.oneOf()
    nondet branches = NAME_LISTS.oneOf()
    nondet base = NAMES.oneOf()
    val nodes = fill(shape, v0, v1, v2)
    val entries = entriesOf(entry_kind, nodes.length())
    val isSubscribed = subscribed(listed, types, event_action, branches, base)
    all {
      trigger_nodes' = nodes,
      trigger_entries' = entries,
      trigger_listed' = listed,
      trigger_types' = types,
      trigger_action' = event_action,
      trigger_branches' = branches,
      trigger_base' = base,
      trigger_subscribed' = isSubscribed,
      trigger_values' = evaluate(nodes),
      trigger_outcome' = outcome(isSubscribed, nodes, entries),
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
    }
  }

  // Review Thread Resolution にイベントを1つ流す。
  action fireReviewThreadResolution = {
    nondet event = RTR_EVENTS.oneOf()
    nondet event_action = RTR_ACTIONS.oneOf()
    nondet base_ref = Set("main", "feature").oneOf()
    nondet changes = CHANGES.oneOf()
    all {
      rtr_event' = event,
      rtr_action' = event_action,
      rtr_base' = base_ref,
      rtr_changes' = changes,
      rtr_outcome' = rtrOutcome(event, event_action, base_ref, changes),
      keepTrigger,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
    }
  }

  action checkCheckout = {
    nondet header = HEADERS.keys().oneOf()
    nondet first_parents = FIRST_PARENT_CHAINS.oneOf()
    nondet base = SHAS.oneOf()
    nondet head_sha = SHAS.oneOf()
    nondet commit = SHAS.oneOf()
    all {
      checkout_parents' = HEADERS.get(header),
      checkout_first_parents' = first_parents,
      checkout_base' = base,
      checkout_head' = head_sha,
      checkout_commit' = commit,
      test_merge_ok' = testMerge(HEADERS.get(header), base, head_sha),
      group_head_ok' = (head_sha != "" and commit == head_sha),
      group_first_parent_ok' = groupFirstParent(commit, base, head_sha, first_parents),
      keepTrigger,
      keepRtr,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
    }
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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
    }
  }

  // 7つの結果を選ぶ。全部が success の組、1つだけが success でない組、どれも自由な組を、同じくらい選ぶ。
  // 結果を独立に選ぶと、1つだけが success でない組（ゲートが1つを見落とす誤りを捕まえる組）はほとんど選ばれない。
  pure val GATE_SHAPES: Set[str] = Set("all", "one", "any")
  pure val NOT_SUCCESS: Set[str] = Set("failure", "cancelled", "skipped", "")

  pure def gateResults(shape: str, at: int, bad: str, picks: List[str]): List[str] =
    if (shape == "all") ["success", "success", "success", "success", "success", "success", "success"]
    else if (shape == "one") [0, 1, 2, 3, 4, 5, 6].foldl([], (rs, i) => rs.append(if (i == at) bad else "success"))
    else picks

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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
    }
  }

  action readQueue = {
    nondet head_ref = REFS.keys().oneOf()
    nondet result = RESULTS.oneOf()
    all {
      queue_ref' = head_ref,
      queue_number' = queueNumber(REFS.get(head_ref)),
      review_result' = result,
      status_success' = (result == "success"),
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
      keepCiCheck,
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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepRequirementsTraceDaily,
      keepCiCheck,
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
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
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
    nondet job = CI_CHECK_JOBS.oneOf()
    nondet lean_only = Set(true, false).oneOf()
    nondet dispatch_filter = CI_CHECK_DISPATCH_FILTERS.oneOf()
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
      ci_job' = job,
      ci_lean_only' = lean_only,
      ci_dispatch_filter' = dispatch_filter,
      ci_job_runs' = ciJobRuns(job, workflow_is_ci, event, lean_only, dispatch_filter),
      ci_syn_suppression' = has_suppression,
      ci_syn_base_named' = base_named,
      ci_syn_base_plan' = plan,
      ci_syn_verdict' = verdict,
      ci_syn_passes' = synCheckPasses(verdict),
      ci_elapsed' = elapsed,
      ci_timeout_mins' = timeout_mins,
      ci_exceeds_margin' = timeMarginExceeded(elapsed, timeout_mins),
      keepTrigger,
      keepRtr,
      keepCheckout,
      keepLean,
      keepVeil,
      keepGate,
      keepQueue,
      keepSweep,
      keepIgnoredTests,
      keepRequirementsTraceDaily,
    }
  }

  action step = any {
    fireTrigger, fireReviewThreadResolution, checkCheckout, decideLean, decideVeil, decideGate, readQueue, decideSweep,
    decideIgnoredTests, decideRequirementsTraceDaily, decideCiCheck,
  }

  // ---------- 不変条件 ----------

  // 購読していないイベントは run を作らない。
  val unsubscribedNeverRuns = (trigger_outcome != "" and not(trigger_subscribed)) implies trigger_outcome == "NoRun"

  // 購読するのは、on: に名前があり、types: と branches: が書いていないか、action と base を含むときで、そのときは
  // 必ず購読する。
  val subscribedNeedsFilters = trigger_subscribed iff and {
    trigger_listed,
    not(trigger_types.listed) or (trigger_action.present and trigger_types.names.indices().exists(i =>
      trigger_types.names[i] == trigger_action.id)),
    not(trigger_branches.listed) or (trigger_base.present and trigger_branches.names.indices().exists(i =>
      trigger_branches.names[i] == trigger_base.id)),
  }

  // on: に名前があり、types: と branches: を書いていなければ、どの action でも購読する。判定が「購読しない」に退化していない。
  val listedWithoutFiltersSubscribes =
    (trigger_outcome != "" and trigger_listed and not(trigger_types.listed) and not(trigger_branches.listed))
      implies trigger_subscribed

  // ジョブができるのは、購読していて、入口の if: のどれかが真のときだけ。
  val evaluatedNeedsTruthyEntry = trigger_outcome == "Evaluated" implies and {
    trigger_subscribed,
    trigger_entries.indices().exists(i => truthy(trigger_values[trigger_entries[i]])),
  }

  // 購読していて、入口の if: がどれも真でなければ、run はできるがジョブは飛ばされる。
  val skippedNeedsNoTruthyEntry = trigger_outcome == "Skipped" implies and {
    trigger_subscribed,
    trigger_entries.indices().forall(i => not(truthy(trigger_values[trigger_entries[i]]))),
  }

  // 購読していて式が正しければ、run はできる（NoRun にも Invalid にもならない）。
  val subscribedValidRuns =
    (trigger_subscribed and valid(trigger_nodes) and
      trigger_entries.indices().forall(i => trigger_entries[i] >= 0 and trigger_entries[i] < trigger_nodes.length()))
      implies (trigger_outcome == "Evaluated" or trigger_outcome == "Skipped")

  // 演算子の意味。! は真偽値、&& は左が真なら右の値、偽なら左の値、|| は左が真なら左の値、偽なら右の値、
  // == と != は真偽値。
  val operatorsKeepTheirMeaning = trigger_values.length() > 0 implies trigger_nodes.indices().forall(i => {
    val n = trigger_nodes[i]
    val v = trigger_values[i]
    if (n.op == "not") v == boolean(not(truthy(trigger_values[n.left])))
    else if (n.op == "and")
      v == (if (truthy(trigger_values[n.left])) trigger_values[n.right] else trigger_values[n.left])
    else if (n.op == "or")
      v == (if (truthy(trigger_values[n.left])) trigger_values[n.left] else trigger_values[n.right])
    else if (n.op == "eq") v.kind == "bool" and (truthy(v) iff same(trigger_values[n.left], trigger_values[n.right]))
    else if (n.op == "ne") v.kind == "bool" and (truthy(v) iff not(same(trigger_values[n.left], trigger_values[n.right])))
    else v == n.leaf
  })

  // undefined と null は、どちらも偽で、互いに等しくない（mjs の ===）。
  val undefinedIsNotNull = not(same(UNDEFINED, NULL)) and not(truthy(UNDEFINED)) and not(truthy(NULL))

  // Review Thread Resolution は、issue_comment と pull_request_review_comment では run を作らない。
  val commentsNeverRun =
    (rtr_event == "issue_comment" or rtr_event == "pull_request_review_comment") implies
      (rtr_outcome == "NoRun" or rtr_outcome == "")

  // ready_for_review と、main 以外へ向けた PR では run を作らない。
  val readyForReviewAndOtherBasesNeverRun =
    (rtr_event == "pull_request" and (rtr_action == "ready_for_review" or rtr_base != "main")) implies
      rtr_outcome == "NoRun"

  // main へ向けた PR の edited は、base が変わったときだけ評価し、ほかは run を作ってジョブを飛ばす。
  val editedEvaluatedOnlyOnBaseChange =
    (rtr_event == "pull_request" and rtr_action == "edited" and rtr_base == "main") implies
      (rtr_outcome == (if (rtr_changes == "base") "Evaluated" else "Skipped"))

  // main へ向けた PR を開く、push する、再び開くと評価する。
  val pullRequestUpdatesEvaluated =
    (rtr_event == "pull_request" and rtr_base == "main" and Set("opened", "synchronize", "reopened").contains(rtr_action))
      implies rtr_outcome == "Evaluated"

  // レビューの submitted、edited、dismissed は、本文やボットかに関係なく評価する（イベントの中身は見ない）。
  val reviewsEvaluated =
    (rtr_event == "pull_request_review" and Set("submitted", "edited", "dismissed").contains(rtr_action))
      implies rtr_outcome == "Evaluated"

  // マージキューの checks_requested、毎日の再評価、手で流す評価は評価する。
  val mergeGroupScheduleAndDispatchEvaluated = and {
    (rtr_event == "merge_group" and rtr_action == "checks_requested") implies rtr_outcome == "Evaluated",
    (rtr_event == "schedule" or rtr_event == "workflow_dispatch") implies rtr_outcome == "Evaluated",
  }

  // CI の checkout が PR のテストマージと認めるのは、base と head が空でなく、親がちょうど base、head の順のときだけ。
  val testMergeNeedsBaseThenHead =
    test_merge_ok implies (checkout_base != "" and checkout_head != "" and checkout_parents.length() == 2 and
      checkout_parents[0] == checkout_base and checkout_parents[1] == checkout_head)

  // 親が base、head の順なら認める。判定が「認めない」に退化していない。
  val matchingTestMergePasses =
    (checkout_base != "" and checkout_head != "" and checkout_parents == [checkout_base, checkout_head])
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

  // 比べられる base が無ければ Veil 全状態検査（標本の定数と到達状態の範囲）を走らせる。
  val veilNoBaseRuns = (veil_reason != "" and not(veil_base_named and veil_base_is_commit)) implies veil_run

  // pull_request と merge_group 以外（push・workflow_dispatch・schedule 等）は base が無いので Fail Closed で走らせる。
  val veilOtherEventsRun = (veil_reason != "" and veil_source == "None") implies veil_run

  // Veil を飛ばすのは、関係するファイルが1つも変わっていないときだけ。
  val veilSkipNeedsNoRelevantChange = not(veil_run) implies not(veil_relevant)

  // 比べられる base があり、関係するファイルが変わっていなければ飛ばす。判定が「いつも走らせる」に退化していない。
  val veilUnchangedSkips =
    (veil_reason != "" and veil_base_named and veil_base_is_commit and not(veil_relevant)) implies not(veil_run)

  // Fraktory CI Gate を通すのは、先頭 6 件（workflow, check, quint, veil, aislop, lean）がすべて success で、
  // かつ qnt_mutants が success か（merge_group に限り）空文字のときだけ。
  // pull_request での空文字と、両イベントでの skipped・failure・cancelled は通さない。
  val gatePassesOnlyWhenAllSucceed =
    gate_passes iff (
      gate_results.length() == 7 and gate_results.indices().forall(i =>
        if (i == 6 and gate_event == "merge_group") gate_results[i] == "success" or gate_results[i] == ""
        else gate_results[i] == "success"
      )
    )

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

  // should_run_ci_job: lean_only = true のとき Lean 以外のジョブは必ずスキップされる。
  val ciJobLeanOnlySkipsNonLean =
    (ci_job != "" and ci_lean_only and ci_job != "Lean") implies not(ci_job_runs)

  // should_run_ci_job: merge_group イベントでは QntMutants ジョブは必ずスキップされる。
  val ciJobMergeGroupSkipsQntMutants =
    (ci_job == "QntMutants" and ci_event == "merge_group") implies not(ci_job_runs)

  // should_run_ci_job: 他ワークフロー（workflow_call、workflow_is_ci = false）からは dispatch_filter に影響されず、
  // lean_only = false かつ QntMutants 以外なら常に実行される。
  val ciJobWorkflowCallUnaffectedByDispatchFilter =
    (ci_job != "" and not(ci_workflow_is_ci) and not(ci_lean_only) and ci_job != "QntMutants") implies ci_job_runs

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

  val workflowInvariant = and {
    unsubscribedNeverRuns,
    subscribedNeedsFilters,
    listedWithoutFiltersSubscribes,
    evaluatedNeedsTruthyEntry,
    skippedNeedsNoTruthyEntry,
    subscribedValidRuns,
    operatorsKeepTheirMeaning,
    undefinedIsNotNull,
    commentsNeverRun,
    readyForReviewAndOtherBasesNeverRun,
    editedEvaluatedOnlyOnBaseChange,
    pullRequestUpdatesEvaluated,
    reviewsEvaluated,
    mergeGroupScheduleAndDispatchEvaluated,
    testMergeNeedsBaseThenHead,
    matchingTestMergePasses,
    groupHeadNeedsSameCommit,
    groupFirstParentNeedsBaseInChain,
    leanNoBaseRuns,
    leanOtherEventsRun,
    leanSkipNeedsNoRelevantChange,
    leanUnchangedSkips,
    veilNoBaseRuns,
    veilOtherEventsRun,
    veilSkipNeedsNoRelevantChange,
    veilUnchangedSkips,
    gatePassesOnlyWhenAllSucceed,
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
    mainPrCiMergeGroupNeverCancels,
    mainPrCiCancelOnlyOnPrSynchronize,
    ciWorkflowCallNeverInterferes,
    ciPushMainNeverCancelsRunning,
    ciPushMainReplacesPendingOnThirdPush,
    synCheckSuppressionAlwaysFails,
    synCheckPrAndMergeGroupRequireBase,
    timeMarginExceedsOnlyAboveEightyPercent,
    ciJobLeanOnlySkipsNonLean,
    ciJobMergeGroupSkipsQntMutants,
    ciJobWorkflowCallUnaffectedByDispatchFilter,
    synCheckBasePullRequestRequiresCommit,
    synCheckBaseMergeGroupRequiresCommit,
    synCheckBasePushSkipsOnZeroBefore,
    synCheckBaseDispatchSkipsOnEmpty,
  }
}
