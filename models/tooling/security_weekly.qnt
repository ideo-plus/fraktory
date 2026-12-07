// security.yml と verification-weekly.yml の run: の判断の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/workflow/trivy と workflow/weekly、MBT の driver は
// crates/fraktory-tool-decision/tests/security_weekly_mbt.rs、Lean の証明は
// verification/lean/FraktoryVerification/Tooling/SecurityWeekly.lean にある。
// 原典は #86 で xtask に移す前の .github/workflows（main の 77b3c59）。
//
// - Trivy の結果を数えるか、ルールの ID ごとの件数、失敗にするか（security.yml の Summarize findings）
// - schedule で前回の run から main が進んだか（verification-weekly.yml の Compare main with the previous scheduled run）
// - Veil のログから読む数と、所要時間の分け方（verification-weekly.yml の Run Veil full-state check）
// - issue に載せるジョブ（verification-weekly.yml の Open an issue）
//
// Quint は文字列の中を読めないので、ログの行は種類と数の組で持ち、MBT の driver が本物の行の文字列に書き起こす。
// ID と SHA は、xtask が振る番号や短い綴りで持つ（workflow.qnt と同じ仕組み）。
module security_weekly {
  // ---------- Trivy ----------

  // section は Vulnerabilities、Misconfigurations、Secrets。status は Misconfigurations の Status。id は ID の番号。
  type Finding = { section: str, status: str, id: int }

  pure val SECTIONS: Set[str] = Set("Vulnerabilities", "Misconfigurations", "Secrets")
  // 大小の違う fail と空は FAIL ではない。
  pure val STATUSES: Set[str] = Set("FAIL", "PASS", "fail", "")
  pure val IDS: List[int] = [1, 2, 3]

  // 数えるのは、脆弱性と秘密の全部と、Status がちょうど FAIL の設定の誤り。
  pure def counted(f: Finding): bool =
    f.section == "Vulnerabilities" or f.section == "Secrets" or (f.section == "Misconfigurations" and f.status == "FAIL")

  pure def occurrences(fs: List[Finding], id: int): int =
    fs.foldl(0, (n, f) => if (counted(f) and f.id == id) n + 1 else n)

  pure def anyCounted(fs: List[Finding]): bool = fs.indices().exists(i => counted(fs[i]))

  // 結果が無いか空なら MissingReport、数える結果があれば Found、無ければ Clean。
  pure def trivyVerdict(nonempty: bool, fs: List[Finding]): str =
    if (not(nonempty)) "MissingReport" else if (anyCounted(fs)) "Found" else "Clean"

  pure val FINDINGS: Set[Finding] = tuples(SECTIONS, STATUSES, Set(1, 2, 3))
    .map(t => { section: t._1, status: t._2, id: t._3 })

  // 結果の並びの形。one-pass は FAIL でない設定の誤りが1つだけ（数えない）、one は数える結果が1つだけ、any は自由な並び。
  // 自由に選ぶと、数えない結果だけの並びがほとんど選ばれない。
  pure val TRIVY_SHAPES: Set[str] = Set("one-pass", "one", "any")

  pure def trivyFindings(shape: str, id: int, status: str, picks: List[Finding], len: int): List[Finding] =
    if (shape == "one-pass") [{ section: "Misconfigurations", status: if (status == "FAIL") "PASS" else status, id: id }]
    else if (shape == "one") [{ section: "Misconfigurations", status: "FAIL", id: id }]
    else picks.slice(0, len)

  var trivy_nonempty: bool
  var trivy_findings: List[Finding]
  var trivy_verdict: str
  var trivy_counts: List[int]

  // ---------- schedule で main が進んだか ----------

  pure val EVENTS: Set[str] = Set("schedule", "workflow_dispatch", "push", "")
  pure val SHAS: Set[str] = Set("A", "B", "")

  // 前回の schedule の run の head を読むのは schedule のときだけ。
  pure def asksPrevious(event: str): bool = event == "schedule"

  // 理由。NotScheduled は schedule でない、Unchanged は前回の head と今の main が同じ、Moved は違う。
  pure def changesReason(event: str, current: str, previous: str): str =
    if (event != "schedule") "NotScheduled" else if (previous == current) "Unchanged" else "Moved"

  pure def changesRun(reason: str): bool = reason != "Unchanged"

  var changes_event: str
  var changes_current: str
  var changes_previous: str
  var changes_asked: bool
  var changes_reason: str
  var changes_run: bool

  // ---------- Veil のログ ----------

  // ログの行。kind は次のどれか。n は行に書く数。
  // ok: [ok] No violation found (<n>ms)、okInline: 前後に文字のある ok、okNoDigits: 数の無い ok
  // explored: [Veil] Explored <n> states.、exploredNoDot: 末尾の . が無い explored
  // elapsed: {"elapsedMs":<n>}、elapsedTwice: {"elapsedMs":0,"elapsedMs":<n>}、elapsedSpace: {"elapsedMs": <n>}
  // marker: [Veil] Running Veil's model checker の行、other: そのほかの行
  type Line = { kind: str, n: int }

  pure val LINE_KINDS: Set[str] = Set(
    "ok", "okInline", "okNoDigits", "explored", "exploredNoDot", "elapsed", "elapsedTwice", "elapsedSpace", "marker",
    "other",
  )
  pure val NUMBERS: Set[int] = Set(0, 7, 120, 4294967296)

  // 行が数を読ませる項目。ok、explored、elapsed のどれか、または none。
  pure def readsAs(l: Line): str =
    if (l.kind == "ok" or l.kind == "okInline") "ok"
    else if (l.kind == "explored") "explored"
    else if (l.kind == "elapsed" or l.kind == "elapsedTwice") "elapsed"
    else "none"

  // 項目の最後の数。無ければ -1。
  pure def lastOf(lines: List[Line], what: str): int =
    lines.foldl(-1, (last, l) => if (readsAs(l) == what) l.n else last)

  pure def hasMarker(lines: List[Line]): bool = lines.indices().exists(i => lines[i].kind == "marker")

  // 秒の差。known が false なら分からない（n/a）。
  type Secs = { known: bool, secs: int }
  pure val UNKNOWN: Secs = { known: false, secs: 0 }
  pure def known(s: int): Secs = { known: true, secs: s }

  var veil_lines: List[Line]
  var veil_ok: int
  var veil_explored: int
  var veil_elapsed: int
  var veil_marker: bool
  var veil_start: int
  var veil_build_end: int
  var veil_end: int
  var veil_total: Secs
  var veil_build: Secs
  var veil_check: Secs

  // ---------- issue に載せるジョブ ----------

  // needs のジョブの並び（changes、model、veil、mutations、lean-from-scratch）の結果。
  pure val RESULTS: Set[str] = Set("success", "failure", "cancelled", "skipped", "")

  pure def failed(result: str): bool = result == "failure" or result == "cancelled"

  // 載せるジョブの添字を、needs の並びの順に。
  pure def failedJobs(results: List[str]): List[int] =
    results.foldl({ i: 0, picked: [] }, (acc, r) => {
      i: acc.i + 1,
      picked: if (failed(r)) acc.picked.append(acc.i) else acc.picked,
    }).picked

  // 5つの結果を選ぶ。全部が success、1つだけが cancelled、どれも自由な組を同じくらい選ぶ。
  pure val REPORT_SHAPES: Set[str] = Set("all", "one-cancelled", "any")

  pure def reportResults(shape: str, at: int, picks: List[str]): List[str] =
    if (shape == "all") ["success", "success", "success", "success", "success"]
    else if (shape == "one-cancelled") [0, 1, 2, 3, 4].foldl([], (rs, i) => rs.append(if (i == at) "cancelled" else "success"))
    else picks

  var report_results: List[str]
  var report_failed: List[int]

  // ---------- 手 ----------

  action init = all {
    trivy_nonempty' = false,
    trivy_findings' = [],
    trivy_verdict' = "",
    trivy_counts' = [0, 0, 0],
    changes_event' = "",
    changes_current' = "",
    changes_previous' = "",
    changes_asked' = false,
    changes_reason' = "",
    changes_run' = true,
    veil_lines' = [],
    veil_ok' = -1,
    veil_explored' = -1,
    veil_elapsed' = -1,
    veil_marker' = false,
    veil_start' = 0,
    veil_build_end' = 0,
    veil_end' = 0,
    veil_total' = UNKNOWN,
    veil_build' = UNKNOWN,
    veil_check' = UNKNOWN,
    report_results' = [],
    report_failed' = [],
  }

  action keepTrivy = all {
    trivy_nonempty' = trivy_nonempty,
    trivy_findings' = trivy_findings,
    trivy_verdict' = trivy_verdict,
    trivy_counts' = trivy_counts,
  }
  action keepChanges = all {
    changes_event' = changes_event,
    changes_current' = changes_current,
    changes_previous' = changes_previous,
    changes_asked' = changes_asked,
    changes_reason' = changes_reason,
    changes_run' = changes_run,
  }
  action keepVeil = all {
    veil_lines' = veil_lines,
    veil_ok' = veil_ok,
    veil_explored' = veil_explored,
    veil_elapsed' = veil_elapsed,
    veil_marker' = veil_marker,
    veil_start' = veil_start,
    veil_build_end' = veil_build_end,
    veil_end' = veil_end,
    veil_total' = veil_total,
    veil_build' = veil_build,
    veil_check' = veil_check,
  }
  action keepReport = all { report_results' = report_results, report_failed' = report_failed }

  // Trivy の結果を1つ要約する。
  action summarizeTrivy = {
    nondet nonempty = Set(true, false).oneOf()
    nondet trivy_shape = TRIVY_SHAPES.oneOf()
    nondet trivy_id = Set(1, 2, 3).oneOf()
    nondet trivy_status = STATUSES.oneOf()
    nondet f0 = FINDINGS.oneOf()
    nondet f1 = FINDINGS.oneOf()
    nondet f2 = FINDINGS.oneOf()
    nondet f3 = FINDINGS.oneOf()
    nondet len = 0.to(4).oneOf()
    val fs = trivyFindings(trivy_shape, trivy_id, trivy_status, [f0, f1, f2, f3], len)
    all {
      trivy_nonempty' = nonempty,
      trivy_findings' = fs,
      trivy_verdict' = trivyVerdict(nonempty, fs),
      trivy_counts' = IDS.foldl([], (cs, id) => cs.append(if (nonempty) occurrences(fs, id) else 0)),
      keepChanges,
      keepVeil,
      keepReport,
    }
  }

  // schedule で前回の run の head と今の main を比べる。
  action compareChanges = {
    nondet event = EVENTS.oneOf()
    nondet current = SHAS.oneOf()
    nondet previous = SHAS.oneOf()
    val reason = changesReason(event, current, previous)
    all {
      changes_event' = event,
      changes_current' = current,
      changes_previous' = previous,
      changes_asked' = asksPrevious(event),
      changes_reason' = reason,
      changes_run' = changesRun(reason),
      keepTrivy,
      keepVeil,
      keepReport,
    }
  }

  // Veil のログを読み、所要時間を分ける。チェッカーの起動の行があれば、その時刻（build_end）で分ける。
  action readVeil = {
    nondet k0 = LINE_KINDS.oneOf()
    nondet k1 = LINE_KINDS.oneOf()
    nondet k2 = LINE_KINDS.oneOf()
    nondet k3 = LINE_KINDS.oneOf()
    nondet n0 = NUMBERS.oneOf()
    nondet n1 = NUMBERS.oneOf()
    nondet n2 = NUMBERS.oneOf()
    nondet n3 = NUMBERS.oneOf()
    nondet line_count = 0.to(4).oneOf()
    nondet start = Set(1000, 2000).oneOf()
    nondet build_end = Set(1000, 1500, 2600).oneOf()
    nondet end = Set(990, 2000, 3000).oneOf()
    val lines = [{ kind: k0, n: n0 }, { kind: k1, n: n1 }, { kind: k2, n: n2 }, { kind: k3, n: n3 }].slice(0, line_count)
    val marker = hasMarker(lines)
    all {
      veil_lines' = lines,
      veil_ok' = lastOf(lines, "ok"),
      veil_explored' = lastOf(lines, "explored"),
      veil_elapsed' = lastOf(lines, "elapsed"),
      veil_marker' = marker,
      veil_start' = start,
      veil_build_end' = build_end,
      veil_end' = end,
      veil_total' = known(end - start),
      veil_build' = if (marker) known(build_end - start) else UNKNOWN,
      veil_check' = if (marker) known(end - build_end) else UNKNOWN,
      keepTrivy,
      keepChanges,
      keepReport,
    }
  }

  // 失敗か時間切れのジョブを選ぶ。
  action reportFailures = {
    nondet report_shape = REPORT_SHAPES.oneOf()
    nondet report_at = 0.to(4).oneOf()
    nondet r0 = RESULTS.oneOf()
    nondet r1 = RESULTS.oneOf()
    nondet r2 = RESULTS.oneOf()
    nondet r3 = RESULTS.oneOf()
    nondet r4 = RESULTS.oneOf()
    val results = reportResults(report_shape, report_at, [r0, r1, r2, r3, r4])
    all {
      report_results' = results,
      report_failed' = failedJobs(results),
      keepTrivy,
      keepChanges,
      keepVeil,
    }
  }

  action step = any { summarizeTrivy, compareChanges, readVeil, reportFailures }

  // ---------- 不変条件 ----------

  // 結果が無いか空なら、MissingReport で失敗にし、件数を出さない。
  val trivyMissingReportFails =
    (trivy_verdict != "" and not(trivy_nonempty)) implies
      (trivy_verdict == "MissingReport" and IDS.indices().forall(i => trivy_counts[i] == 0))

  // 結果があれば、数える結果があるときだけ Found（失敗）にする。
  val trivyFoundIffCounted =
    (trivy_verdict != "" and trivy_nonempty) implies
      ((trivy_verdict == "Found") iff trivy_findings.indices().exists(i => counted(trivy_findings[i])))

  // 結果があり、数える結果が無ければ Clean。判定が「いつも失敗」に退化していない。
  val trivyCleanWithoutCounted =
    (trivy_verdict != "" and trivy_nonempty and not(trivy_findings.indices().exists(i => counted(trivy_findings[i]))))
      implies trivy_verdict == "Clean"

  // ID ごとの件数は、その ID の数える結果の数。
  val trivyCountsAreCountedFindings =
    (trivy_verdict != "" and trivy_nonempty) implies IDS.indices().forall(k =>
      trivy_counts[k] == trivy_findings.indices().filter(i =>
        counted(trivy_findings[i]) and trivy_findings[i].id == IDS[k]).size())

  // 設定の誤りを数えるのは、Status がちょうど FAIL のときだけ。脆弱性と秘密は Status に関係なく数える。
  val trivyMisconfigurationNeedsFail = SECTIONS.forall(s => STATUSES.forall(st =>
    counted({ section: s, status: st, id: 1 }) iff (s != "Misconfigurations" or st == "FAIL")))

  // 失敗にするのは、件数の表に1行以上あるときだけ（表と終了コードが合う）。
  val trivyFoundIffTableHasRows =
    (trivy_verdict != "" and trivy_nonempty) implies
      ((trivy_verdict == "Found") iff IDS.indices().exists(k => trivy_counts[k] > 0))

  // schedule でなければ、前回の run を読まずに動かす。
  val changesOtherEventsRun =
    (changes_reason != "" and changes_event != "schedule") implies (changes_run and not(changes_asked))

  // schedule なら前回の run の head を読む。
  val changesScheduleAsksPrevious = (changes_reason != "" and changes_event == "schedule") implies changes_asked

  // schedule で前回の head と今の main が同じなら動かさない。
  val changesSameHeadSkips =
    (changes_event == "schedule" and changes_previous == changes_current and changes_reason != "") implies
      not(changes_run)

  // schedule で前回の head と今の main が違えば動かす。前回の run が無い（空）も違うとみなす。
  val changesMovedRuns =
    (changes_event == "schedule" and changes_previous != changes_current and changes_reason != "") implies changes_run

  // 動かさないのは、schedule で前回の head と今の main が同じときだけ。
  val changesSkipNeedsSameHead =
    not(changes_run) implies (changes_event == "schedule" and changes_previous == changes_current)

  // 読む数は、その項目を読ませる行のうち最後の行の数。そういう行が無ければ読まない（-1）。
  pure def readsLast(lines: List[Line], what: str, v: int): bool =
    if (lines.indices().exists(i => readsAs(lines[i]) == what))
      lines.indices().exists(i => and {
        readsAs(lines[i]) == what,
        lines[i].n == v,
        lines.indices().forall(j => j > i implies readsAs(lines[j]) != what),
      })
    else v == -1

  val veilReadsTheLastNumber = and {
    readsLast(veil_lines, "ok", veil_ok),
    readsLast(veil_lines, "explored", veil_explored),
    readsLast(veil_lines, "elapsed", veil_elapsed),
  }

  // 形の崩れた行（数の無い ok、. の無い explored、: の後に空白のある elapsed）からは読まない。
  val veilIgnoresMalformedLines =
    veil_lines.indices().forall(i =>
      (veil_lines[i].kind == "okNoDigits" or veil_lines[i].kind == "exploredNoDot" or
        veil_lines[i].kind == "elapsedSpace" or veil_lines[i].kind == "marker" or veil_lines[i].kind == "other")
        implies readsAs(veil_lines[i]) == "none")

  // 合計は開始から終了まで。時計が戻れば負になる（前の bash の算術と同じ）。
  val veilTotalIsEndMinusStart = veil_total.known implies veil_total.secs == veil_end - veil_start

  // チェッカーの起動の行が無ければ、構築と探索の時間は分からない（n/a）。
  val veilNoMarkerUnknown = not(veil_marker) implies (not(veil_build.known) and not(veil_check.known))

  // 起動の行があれば、構築と探索の時間の和が合計になる。
  val veilSplitSumsToTotal =
    veil_marker implies (veil_build.known and veil_check.known and veil_build.secs + veil_check.secs == veil_total.secs)

  // 載せるのは、結果が failure か cancelled のジョブだけで、全部を載せる。
  val reportSelectsFailureAndCancelled =
    report_results.indices().forall(i => report_failed.indices().exists(j => report_failed[j] == i) iff
      failed(report_results[i]))

  // 載せる順は needs の並びの順。
  val reportKeepsTheOrder =
    report_failed.indices().forall(j => j == 0 or report_failed[j - 1] < report_failed[j])

  val securityWeeklyInvariant = and {
    trivyMissingReportFails,
    trivyFoundIffCounted,
    trivyCleanWithoutCounted,
    trivyCountsAreCountedFindings,
    trivyMisconfigurationNeedsFail,
    trivyFoundIffTableHasRows,
    changesOtherEventsRun,
    changesScheduleAsksPrevious,
    changesSameHeadSkips,
    changesMovedRuns,
    changesSkipNeedsSameHead,
    veilReadsTheLastNumber,
    veilIgnoresMalformedLines,
    veilTotalIsEndMinusStart,
    veilNoMarkerUnknown,
    veilSplitSumsToTotal,
    reportSelectsFailureAndCancelled,
    reportKeepsTheOrder,
  }
}
