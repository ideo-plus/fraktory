// GitHub Actions の workflow のトリガ評価と Review Thread Resolution 購読の参照モデル。
// 運用系サブシステム（マージキュー・スイープ・ignored・日次）は models/tooling/workflow_ops.qnt、
// CI 実行制御（checkout・Lean 変更判定・Wave 6 CI 検査）は models/tooling/workflow_ci.qnt、
// Fraktory CI Gate・Veil 変更判定・CI ジョブ選択は models/tooling/workflow_gate_veil.qnt を単一正本とする。
// 判断の Rust は crates/fraktory-tool-decision/src/workflow/trigger、MBT の driver は
// crates/fraktory-tool-decision/tests/workflow_mbt.rs、Lean の証明は
// verification/lean/FraktoryVerification/Tooling/Workflow.lean にある。
// 原典は #83 で xtask に移す前の scripts/test-workflow-triggers.mjs と .github/workflows（main の 20ceb35）。
//
// - イベントで workflow の run とジョブができるか（test-workflow-triggers.mjs の subscribed、outcome、evaluate）
// - Review Thread Resolution の購読の決まり（review-thread-resolution.yml）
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
    }
  }

  action step = any { fireTrigger, fireReviewThreadResolution }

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
  }
}
