// TAKT の検査ゲート（scripts/takt/gate.sh）の判断の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/gate、MBT の driver は crates/fraktory-tool-decision/tests/gate_mbt.rs、
// Lean の証明は verification/lean/FraktoryVerification/Tooling/Gate.lean にある。
// 原典は #54 で xtask に移す前の scripts/takt/gate.sh（main の 945a045）で、行番号はその版を指す。
//
// - 差分から各ゲートの対象を決める処理（gate.sh:140、159、167、178、185 の grep -E）
// - 検査の結果から Outcome を決める処理（gate.sh:138-204）
// - 標準エラーに出す量を TAKT の上限に収める処理（gate.sh:28-39）
// - Lean に変換する crate を verify-lean.sh の translate の行から読む処理（gate.sh:91-100）
//
// Quint は文字列を等しいかしか比べられないので、パスと verify-lean.sh の行は、綴りから構造への表で持つ。
// driver は綴りを Rust の判断の関数に渡し、その結果をこの状態と照合する（models/attractor/value_rules.qnt と同じ仕組み）。
module gate {
  type Gate = Red | Rust | Quint | QntMutants | Lean | Mutants
  type Outcome = Success | PartialSuccess | Retry | Fail | Skipped
  type TargetRule = RustOrQuint | Qnt | VerifiedByLean | ProductionRust
  type Suffix = RsFile | QntFile | OtherFile

  // パスのディレクトリの部分（ファイル名を除く）と、末尾が .rs か .qnt か。
  type Path = { dirs: List[str], suffix: Suffix }

  // 検査の結果。true はその検査が通った（終了コード 0）ことを表す。red_tests は RED を確かめるテストで、通ることは
  // ゲートにとっては失敗である。mutants_status は cargo-mutants の終了コード。
  type Observed = {
    red_tests: bool,
    failure_points_at_change: bool,
    fmt: bool,
    clippy: bool,
    tests: bool,
    verify_model: bool,
    test_model: bool,
    mutate_model_task: bool,
    mutate_model: bool,
    verify_lean: bool,
    mutants_status: int,
    missed_mutants: bool,
  }

  pure val GATES: Set[Gate] = Set(Red, Rust, Quint, QntMutants, Lean, Mutants)

  pure def gateName(g: Gate): str = match g {
    | Red => "red"
    | Rust => "rust"
    | Quint => "quint"
    | QntMutants => "qnt-mutants"
    | Lean => "lean"
    | Mutants => "mutants"
  }

  pure def outcomeName(o: Outcome): str = match o {
    | Success => "SUCCESS"
    | PartialSuccess => "PARTIAL_SUCCESS"
    | Retry => "RETRY"
    | Fail => "FAIL"
    | Skipped => "SKIPPED"
  }

  // gate.sh:140、159、167、178、185。rust は対象を見ない。
  pure def targetRule(g: Gate): TargetRule = match g {
    | Red => RustOrQuint
    | Rust => RustOrQuint
    | Quint => RustOrQuint
    | QntMutants => Qnt
    | Lean => VerifiedByLean
    | Mutants => ProductionRust
  }

  // 変更したファイルの綴り -> 構造。
  pure val PATHS: str -> Path = Map(
    "crates/fraktory-domain/src/attractor.rs" -> { dirs: ["crates", "fraktory-domain", "src"], suffix: RsFile },
    "crates/fraktory-domain/src/attractor/node_id.rs" -> { dirs: ["crates", "fraktory-domain", "src", "attractor"], suffix: RsFile },
    "crates/fraktory-domain/tests/node_id.rs" -> { dirs: ["crates", "fraktory-domain", "tests"], suffix: RsFile },
    "crates/fraktory-domain/src.rs" -> { dirs: ["crates", "fraktory-domain"], suffix: RsFile },
    "crates/fraktory-domain/Cargo.toml" -> { dirs: ["crates", "fraktory-domain"], suffix: OtherFile },
    "crates/fraktory-domainx/src/lib.rs" -> { dirs: ["crates", "fraktory-domainx", "src"], suffix: RsFile },
    "crates/fraktory-tool-decision/src/gate.rs" -> { dirs: ["crates", "fraktory-tool-decision", "src"], suffix: RsFile },
    "crates/src/lib.rs" -> { dirs: ["crates", "src"], suffix: RsFile },
    "xtask/src/gate.rs" -> { dirs: ["xtask", "src"], suffix: RsFile },
    "models/tooling/gate.qnt" -> { dirs: ["models", "tooling"], suffix: QntFile },
    "models/attractor/value_rules.qnt.md" -> { dirs: ["models", "attractor"], suffix: OtherFile },
    "scripts/qnt" -> { dirs: ["scripts"], suffix: OtherFile },
    "verification/lean/FraktoryVerification/Tooling/Gate.lean" -> { dirs: ["verification", "lean", "FraktoryVerification", "Tooling"], suffix: OtherFile },
    "verification/lean" -> { dirs: ["verification"], suffix: OtherFile },
    "verification/leanx/a.lean" -> { dirs: ["verification", "leanx"], suffix: OtherFile },
  )

  // verify-lean.sh の1行の綴り -> sed -n 's|^  translate \([^ ]*\) .*|\1|p' が出す crate のディレクトリ（0個か1個）。
  // ディレクトリは / で分けた部分の列で持つ。空のディレクトリは [""] で、/ で始まるパスにしか当たらない。
  pure val SCRIPT_LINES: str -> List[List[str]] = Map(
    "  translate crates/fraktory-domain fraktory_domain x" -> [["crates", "fraktory-domain"]],
    "  translate crates/fraktory-tool-decision fraktory_tool_decision x" -> [["crates", "fraktory-tool-decision"]],
    "  translate  crates/fraktory-domainx y" -> [[""]],
    "   translate crates/fraktory-domainx y" -> [],
    "translate crates/fraktory-domainx y" -> [],
    "  translate crates/fraktory-domainx" -> [],
    "# translate <crate のディレクトリ>" -> [],
  )

  pure val SCRIPTS: Set[List[str]] = Set(
    [
      "# translate <crate のディレクトリ>",
      "  translate crates/fraktory-domain fraktory_domain x",
      "  translate crates/fraktory-tool-decision fraktory_tool_decision x",
    ],
    ["  translate crates/fraktory-tool-decision fraktory_tool_decision x"],
    [],
    ["translate crates/fraktory-domainx y", "  translate crates/fraktory-domainx"],
    ["  translate  crates/fraktory-domainx y"],
    ["  translate  crates/fraktory-domainx y", "  translate crates/fraktory-domain fraktory_domain x"],
    ["   translate crates/fraktory-domainx y", "  translate crates/fraktory-tool-decision fraktory_tool_decision x"],
  )

  // 変更したファイルの組。どのゲートにも対象が無い組と、ゲートごとに対象の有無が分かれる組を、同じくらいの数だけ置く。
  // PATHS のすべての部分集合から選ぶと、対象が1つも無い組はほとんど選ばれない。
  pure val CHANGE_SETS: Set[Set[str]] = Set(
    Set(),
    Set("models/attractor/value_rules.qnt.md", "scripts/qnt"),
    Set("crates/fraktory-domain/Cargo.toml"),
    Set("verification/lean/FraktoryVerification/Tooling/Gate.lean"),
    Set("verification/lean", "verification/leanx/a.lean"),
    Set("crates/fraktory-domain/tests/node_id.rs"),
    Set("crates/fraktory-domain/src/attractor.rs"),
    Set("crates/fraktory-domain/src.rs", "crates/src/lib.rs"),
    Set("crates/fraktory-domainx/src/lib.rs"),
    Set("crates/fraktory-domain/src/attractor/node_id.rs", "models/tooling/gate.qnt"),
    Set("models/tooling/gate.qnt"),
    Set("xtask/src/gate.rs", "crates/fraktory-tool-decision/src/gate.rs"),
  )

  pure val MUTANTS_STATUSES: Set[int] = Set(0, 1, 2, 3, 4, 101)

  pure def isPrefix(prefix: List[str], l: List[str]): bool =
    prefix.length() <= l.length() and prefix.indices().forall(i => prefix[i] == l[i])

  // gate.sh:91-100。sed の出した行を順に並べる。
  pure def leanDirs(script: List[str]): List[List[str]] =
    script.foldl([], (dirs, line) => dirs.concat(SCRIPT_LINES.get(line)))

  // gate.sh:95-98。sed の出力を | でつないで空なら、判定できずに終了コード 1 で止まる。
  pure def leanDirsReadable(script: List[str]): bool = {
    val dirs = leanDirs(script)
    dirs.length() >= 2 or (dirs.length() == 1 and dirs[0] != [""])
  }

  // gate.sh:140、159、167、178、185 の grep -E。
  pure def isTarget(rule: TargetRule, p: Path, script: List[str]): bool = match rule {
    | RustOrQuint => p.suffix == RsFile or p.suffix == QntFile
    | Qnt => p.suffix == QntFile
    | VerifiedByLean => isPrefix(["verification", "lean"], p.dirs) or leanDirs(script).foldl(false, (found, d) => found or isPrefix(d, p.dirs))
    | ProductionRust => and {
        p.dirs.length() >= 3,
        p.dirs[0] == "crates",
        p.dirs[1] != "",
        p.dirs[2] == "src",
        p.suffix == RsFile,
      }
  }

  pure def hasTarget(g: Gate, changed: Set[str], script: List[str]): bool =
    g != Rust and changed.exists(path => isTarget(targetRule(g), PATHS.get(path), script))

  // gate.sh:138-204。最初に通らなかった検査で終わる。理由の名前は Rust の gate::Reason の名前と同じ。
  pure def decision(g: Gate, targets: bool, o: Observed): (Outcome, str) = match g {
    | Red =>
      if (not(targets)) (Retry, "NoTestChange")
      else if (o.red_tests) (Retry, "PassedBeforeImplementation")
      else if (not(o.failure_points_at_change)) (Retry, "FailureUnrelatedToChange")
      else (Success, "Red")
    | Rust =>
      if (not(o.fmt)) (Fail, "FormattingDiffers")
      else if (not(o.clippy)) (Fail, "ClippyWarned")
      else if (not(o.tests)) (Fail, "TestsFailed")
      else (Success, "RustPassed")
    | Quint =>
      if (not(targets)) (Skipped, "NoRustOrQuintChange")
      else if (not(o.verify_model)) (Fail, "ModelCheckFailed")
      else if (not(o.test_model)) (Fail, "ModelConformanceFailed")
      else (Success, "QuintPassed")
    | QntMutants =>
      if (not(targets)) (Skipped, "NoQntChange")
      else if (not(o.mutate_model_task)) (Fail, "MutateModelTaskMissing")
      else if (not(o.mutate_model)) (Fail, "QntMutantSurvived")
      else (Success, "QntMutantsRejected")
    | Lean =>
      if (not(targets)) (Skipped, "NoLeanChange")
      else if (not(o.verify_lean)) (Fail, "LeanFailed")
      else (Success, "LeanPassed")
    | Mutants =>
      // cargo-mutants は時間切れ（3）を見逃し（2）より優先して返すので、3 でも missed.txt を見る（gate.sh:192-195）。
      val status = if (o.mutants_status == 3 and o.missed_mutants) 2 else o.mutants_status
      if (not(targets)) (Skipped, "NoProductionChange")
      else if (status == 0) (Success, "AllMutantsCaught")
      else if (status == 3) (PartialSuccess, "MutantsTimedOut")
      else if (status == 2) (Fail, "MutantsMissed")
      else if (status == 4) (Fail, "BaselineFailed")
      else (Fail, "MutantsExited")
  }

  // ゲートにとっての検査の失敗。decision と同じ式で書かない。変異が decision に当たったときに、ここが巻き込まれないようにするため。
  // red は、テストが通ったこと（RED にならない）と、失敗が変更を指さないことが失敗である。
  pure def checkFailed(g: Gate, targets: bool, o: Observed): bool = match g {
    | Red => targets and (o.red_tests or not(o.failure_points_at_change))
    | Rust => not(o.fmt and o.clippy and o.tests)
    | Quint => targets and not(o.verify_model and o.test_model)
    | QntMutants => targets and not(o.mutate_model_task and o.mutate_model)
    | Lean => targets and not(o.verify_lean)
    | Mutants => targets and ((o.mutants_status != 0 and o.mutants_status != 3) or (o.mutants_status == 3 and o.missed_mutants))
  }

  // ゲートのすべての検査が通った。
  pure def everyCheckPassed(g: Gate, targets: bool, o: Observed): bool = match g {
    | Red => targets and not(o.red_tests) and o.failure_points_at_change
    | Rust => o.fmt and o.clippy and o.tests
    | Quint => targets and o.verify_model and o.test_model
    | QntMutants => targets and o.mutate_model_task and o.mutate_model
    | Lean => targets and o.verify_lean
    | Mutants => targets and o.mutants_status == 0
  }

  // gate.sh:28-39 と TAKT の上限。標準エラーには、理由の行と、ログの末尾 40 行の各行の先頭 300 バイトを、それぞれ改行つきで出す。
  // TAKT は標準出力と標準エラーを UTF-8 として読み、合計が 65536 バイトを超えると工程を失敗にする。不正なバイトは
  // U+FFFD（3 バイト）に置き換わるので、1 バイトが 3 バイトに数えられうる。標準出力の語は最長で 15 バイト。
  pure val TAKT_OUTPUT_LIMIT = 65536
  pure val LONGEST_WORD = 15
  pure val TAIL_LINES = 40
  pure val LINE_BYTES = 300
  pure val STDERR_LIMIT = 21840
  pure val HEADER_LIMIT = STDERR_LIMIT - 1 - TAIL_LINES * (LINE_BYTES + 1)

  pure def min(a: int, b: int): int = if (a < b) a else b

  // 理由の行が header_len バイトで、ログが line_count 行（各行 line_len バイト）のときに書くバイト数。
  pure def stderrBytes(headerLen: int, lineCount: int, lineLen: int): int =
    min(headerLen, HEADER_LIMIT) + 1 + min(lineCount, TAIL_LINES) * (min(lineLen, LINE_BYTES) + 1)

  pure val HEADER_LENS: Set[int] = Set(0, 1, 300, 9799, 9800, 70000)
  pure val LINE_COUNTS: Set[int] = Set(0, 1, 39, 40, 41, 200)
  pure val LINE_LENS: Set[int] = Set(0, 1, 299, 300, 301, 5000)

  // 直前に流したゲートと、その検査の結果の要約（checkFailed と everyCheckPassed）。照合はしない（driver は action の引数として
  // 受け取る）。不変条件が入力を見るために持つ。
  var last_gate: Gate
  var check_failed: bool
  var every_check_passed: bool
  // 直前に流したゲートの結果。outcome は Outcome の語で、まだ流していないか、判定できずに止まったときは ""。
  var gate_name: str
  var has_target: bool
  var outcome: str
  var reason: str
  // 直前に計画した標準エラーのバイト数。まだ計画していなければ 0。
  var stderr_bytes: int

  action init = all {
    last_gate' = Rust,
    check_failed' = false,
    every_check_passed' = false,
    gate_name' = "",
    has_target' = false,
    outcome' = "",
    reason' = "",
    stderr_bytes' = 0,
  }

  action runGate = {
    nondet gate_text = GATES.map(gateName).oneOf()
    nondet g = GATES.filter(candidate => gateName(candidate) == gate_text).oneOf()
    nondet changed = CHANGE_SETS.oneOf()
    nondet script = SCRIPTS.oneOf()
    nondet red_tests = Set(true, false).oneOf()
    nondet failure_points_at_change = Set(true, false).oneOf()
    nondet fmt = Set(true, false).oneOf()
    nondet clippy = Set(true, false).oneOf()
    nondet tests = Set(true, false).oneOf()
    nondet verify_model = Set(true, false).oneOf()
    nondet test_model = Set(true, false).oneOf()
    nondet mutate_model_task = Set(true, false).oneOf()
    nondet mutate_model = Set(true, false).oneOf()
    nondet verify_lean = Set(true, false).oneOf()
    nondet mutants_status = MUTANTS_STATUSES.oneOf()
    nondet missed_mutants = Set(true, false).oneOf()
    val o: Observed = {
      red_tests: red_tests,
      failure_points_at_change: failure_points_at_change,
      fmt: fmt,
      clippy: clippy,
      tests: tests,
      verify_model: verify_model,
      test_model: test_model,
      mutate_model_task: mutate_model_task,
      mutate_model: mutate_model,
      verify_lean: verify_lean,
      mutants_status: mutants_status,
      missed_mutants: missed_mutants,
    }
    val targets = hasTarget(g, changed, script)
    val result = decision(g, targets, o)
    // gate.sh:176 は、対象を見る前に変換する crate を読み、読めなければ判定できずに止まる。
    val stopped = g == Lean and not(leanDirsReadable(script))
    all {
      last_gate' = g,
      check_failed' = checkFailed(g, targets, o),
      every_check_passed' = everyCheckPassed(g, targets, o),
      gate_name' = gate_text,
      has_target' = targets,
      outcome' = if (stopped) "" else outcomeName(result._1),
      reason' = if (stopped) "LeanCratesUnreadable" else result._2,
      stderr_bytes' = stderr_bytes,
    }
  }

  action planStderr = {
    nondet header_len = HEADER_LENS.oneOf()
    nondet line_count = LINE_COUNTS.oneOf()
    nondet line_len = LINE_LENS.oneOf()
    nondet trailing_newline = Set(true, false).oneOf()
    all {
      stderr_bytes' = stderrBytes(header_len, line_count, line_len),
      last_gate' = last_gate,
      check_failed' = check_failed,
      every_check_passed' = every_check_passed,
      gate_name' = gate_name,
      has_target' = has_target,
      outcome' = outcome,
      reason' = reason,
    }
  }

  action step = any { runGate, planStderr }

  // 対象のファイルが1つも無いゲートは、red なら RETRY、rust 以外のほかのゲートなら SKIPPED になり、SUCCESS にならない。
  val noTargetIsSkipped =
    (gate_name != "" and last_gate != Rust and not(has_target) and outcome != "") implies
      outcome == (if (last_gate == Red) "RETRY" else "SKIPPED")

  // 検査が1つでも失敗したら、SUCCESS も PARTIAL_SUCCESS も返さない。
  val failedCheckNeverSucceeds =
    (gate_name != "" and check_failed) implies
      not(outcome == "SUCCESS" or outcome == "PARTIAL_SUCCESS")

  // SUCCESS は、ゲートのすべての検査が通ったときだけ返す。
  val successNeedsEveryCheck =
    outcome == "SUCCESS" implies every_check_passed

  // 標準エラーに書く量は、標準出力の語と合わせて、TAKT が数える量で上限を超えない。
  val stderrWithinLimit = 3 * stderr_bytes + LONGEST_WORD <= TAKT_OUTPUT_LIMIT

  val gateInvariant = and {
    noTargetIsSkipped,
    failedCheckNeverSucceeds,
    successNeedsEveryCheck,
    stderrWithinLimit,
  }

  pure val OUTCOME_WORDS: Set[str] = Set("", "SUCCESS", "PARTIAL_SUCCESS", "RETRY", "FAIL", "SKIPPED")
  pure val REASONS: Set[str] = Set(
    "", "LeanCratesUnreadable", "NoTestChange", "PassedBeforeImplementation", "FailureUnrelatedToChange", "Red",
    "FormattingDiffers", "ClippyWarned", "TestsFailed", "RustPassed", "NoRustOrQuintChange", "ModelCheckFailed",
    "ModelConformanceFailed", "QuintPassed", "NoQntChange", "MutateModelTaskMissing", "QntMutantSurvived",
    "QntMutantsRejected", "NoLeanChange", "LeanFailed", "LeanPassed", "NoProductionChange", "AllMutantsCaught",
    "MutantsTimedOut", "MutantsMissed", "BaselineFailed", "MutantsExited",
  )

  // quint verify --inductive-invariant gateInductive で確かめる帰納的な不変条件。状態の各変数の取りうる値の範囲と、
  // gateInvariant の論理積。どの手も直前の状態を見ずに結果を決めるので、gateInvariant はそのまま帰納的になる。
  val gateInductive = and {
    last_gate.in(GATES),
    gate_name.in(GATES.map(gateName).union(Set(""))),
    has_target.in(Set(true, false)),
    check_failed.in(Set(true, false)),
    every_check_passed.in(Set(true, false)),
    outcome.in(OUTCOME_WORDS),
    reason.in(REASONS),
    stderr_bytes.in(0.to(STDERR_LIMIT)),
    gateInvariant,
  }
}
