import FraktoryVerification.Generated.FraktoryToolDecision
open Aeneas Aeneas.Std Result

/-!
検査ゲート（`scripts/takt/gate.sh` が呼ぶ `cargo xtask gate` の `fraktory_tool_decision::gate`）の判断の証明。

翻訳元の Quint のモデルは `models/tooling/gate.qnt` で、定理の名前はその不変条件の名前に合わせる。各定理の
`Quint:` の行が、対応する不変条件を指す。

| Quint の不変条件 | 定理 |
| --- | --- |
| `noTargetIsSkipped` | `noTargetIsSkipped` |
| `failedCheckNeverSucceeds` | `failedCheckNeverSucceeds` |
| `successNeedsEveryCheck` | `successNeedsEveryCheck` |
| `stderrWithinLimit` | `stderrWithinLimit` |

Quint には panic が無いので、「どの入力でも panic しない」は Lean だけで示す（`*_no_panic` と各 `*_spec`）。
さらに、Quint では表せないバイト列の判断（`TranslateDir::find` / `TranslateDir::readable`、
`TargetRule::any`、`failure_points_at_change`）については、ASCII バイト列と規則述語をここに直接書き、
実装の結果がその規則述語と同値であることを定理として示す（`TranslateDir.find_equiv_spec`、
`TranslateDir.readable_spec`、`TargetRule.any_spec`、`failure_points_at_change_spec`）。

理由ごとの結果の語、ゲートにとっての検査の失敗（`CheckFailed`）、すべての検査が通ったこと（`EveryCheckPassed`）は、
Rust の関数を参照せずに、`gate.qnt` の `decision`、`checkFailed`、`everyCheckPassed` を写してここに直接書く。
Rust の側を壊すと証明が落ちるようにするためである。
-/

-- merge_pr の証明と同じ名前（`decide_no_panic` など）を使うので、名前空間を分ける。
namespace fraktory_tool_decision.Gate

open gate.gate_kind gate.observations gate.reason gate.outcome gate.step gate.run gate.need gate.check
open gate.target_rule

deriving instance DecidableEq for gate.gate_kind.GateKind

/-- 理由ごとの結果の語。`gate.qnt` の `decision` が返す組の1つ目。 -/
def GateOutcomeOf : Reason → Outcome
  | .Red | .RustPassed | .QuintPassed | .QntMutantsRejected | .LeanPassed | .AllMutantsCaught => .Success
  | .MutantsTimedOut => .PartialSuccess
  | .NoTestChange | .PassedBeforeImplementation | .FailureUnrelatedToChange => .Retry
  | .NoRustOrQuintChange | .NoQntChange | .NoLeanChange | .NoProductionChange => .Skipped
  | _ => .Fail

/-- `gate.qnt` の `checkFailed`。ゲートにとっての検査の失敗で、観測したものだけを見る。red は、テストが通ったこと
（RED にならない）と、失敗が変更を指さないことが失敗である。mutants は、終了コードが 0 でも 3 でもないか、
3 で `missed.txt` が空でないことが失敗である。 -/
def CheckFailed : GateKind → Observations → Prop
  | .Red, o => o.targets = some true ∧ (o.red_tests = some .Passed ∨ o.failure_points_at_change = some false)
  | .Rust, o => o.fmt = some .Failed ∨ o.clippy = some .Failed ∨ o.tests = some .Failed
  | .Quint, o => o.targets = some true ∧ (o.verify_model = some .Failed ∨ o.test_model = some .Failed)
  | .QntMutants, o => o.targets = some true ∧ (o.mutate_model_task = some false ∨ o.mutate_model = some .Failed)
  | .Lean, o => o.targets = some true ∧ o.verify_lean = some .Failed
  | .Mutants, o => o.targets = some true ∧ ∃ s : Std.U32, o.mutants = some s ∧
      ((s.val ≠ 0 ∧ s.val ≠ 3) ∨ (s.val = 3 ∧ o.missed_mutants = some true))

/-- `gate.qnt` の `everyCheckPassed`。ゲートのすべての検査が通った。 -/
def EveryCheckPassed : GateKind → Observations → Prop
  | .Red, o => o.targets = some true ∧ o.red_tests = some .Failed ∧ o.failure_points_at_change = some true
  | .Rust, o => o.fmt = some .Passed ∧ o.clippy = some .Passed ∧ o.tests = some .Passed
  | .Quint, o => o.targets = some true ∧ o.verify_model = some .Passed ∧ o.test_model = some .Passed
  | .QntMutants, o => o.targets = some true ∧ o.mutate_model_task = some true ∧ o.mutate_model = some .Passed
  | .Lean, o => o.targets = some true ∧ o.verify_lean = some .Passed
  | .Mutants, o => o.targets = some true ∧ ∃ s : Std.U32, o.mutants = some s ∧ s.val = 0

/-- 求めたものが、まだ観測していないものである。xtask は観測を1つずつ埋めるので、`decide` を呼ぶループは
観測の項目の数（13）以内で止まる。 -/
def NotObserved (o : Observations) : Need → Prop
  | .Targets _ => o.targets = none
  | .Run .RedTests => o.red_tests = none
  | .Run .Fmt => o.fmt = none
  | .Run .Clippy => o.clippy = none
  | .Run .Tests => o.tests = none
  | .Run .VerifyModel => o.verify_model = none
  | .Run .TestModel => o.test_model = none
  | .Run .MutateModel => o.mutate_model = none
  | .Run .VerifyLean => o.verify_lean = none
  | .FailurePointsAtChange => o.failure_points_at_change = none
  | .MutateModelTask => o.mutate_model_task = none
  | .Mutants => o.mutants = none
  | .MissedMutants => o.missed_mutants = none

/-- 理由ごとの結果の語は、上の表と一致する。 -/
theorem Reason.outcome_spec (r : Reason) : Reason.outcome r ⦃ x => x = GateOutcomeOf r ⦄ := by
  unfold Reason.outcome
  cases r <;> simp [GateOutcomeOf]

/-! ### ゲートごとの判断

`decide` は、ゲートごとの関数（`decide_red` など）に振り分けるだけである。性質はゲートごとに示し、`decide` の定理は
ゲートで場合分けしてそれらを使う（全部を一度に展開すると、Lean の whnf が heartbeat の上限に達する）。
どの補題も、関数を展開して `match` と `if` を残らず場合分けし、`simp only` で結果の語の表と仮定を開いてから、
観測の仮定と枝の条件が矛盾する枝を `agrind` で閉じる。 -/

-- ゲートごとの関数の `match` と `if` を残らず場合分けし、仮定から各枝を閉じる。観測を項目ごとの変数に分けておくと、
-- 枝の条件（`o.fmt = some .Passed` など）が `subst_vars` で仮定に代入され、矛盾が等式の形で見える。
-- 補題の引数 `o` を名前で指すので、hygiene を切る。
set_option hygiene false in
local macro "gate_cases" : tactic =>
  `(tactic| (cases o <;> (repeat' split) <;> subst_vars <;>
    simp only [WP.spec_ok, Step.Finish.injEq, Step.Observe.injEq, reduceCtorEq, forall_eq', forall_const,
      Option.some.injEq, GateOutcomeOf, CheckFailed, EveryCheckPassed, NotObserved, gate.decide.MUTANTS_TIMED_OUT,
      gate.decide.MUTANTS_MISSED, gate.decide.MUTANTS_BASELINE_FAILED, true_and, exists_eq_left, exists_eq_left']
      at * <;>
    agrind))

theorem decide_red_no_panic (o : Observations) : gate.decide.decide_red o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_red
  gate_cases

theorem decide_red_failed (o : Observations) (hf : CheckFailed .Red o) :
    gate.decide.decide_red o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_red
  gate_cases

theorem decide_red_observe (o : Observations) :
    gate.decide.decide_red o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_red
  gate_cases

theorem decide_red_success (o : Observations) :
    gate.decide.decide_red o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .Red o ⦄ := by
  unfold gate.decide.decide_red
  gate_cases

theorem decide_red_no_target (o : Observations) (ht : o.targets = some false) :
    gate.decide.decide_red o ⦃ s => ∃ r, s = .Finish r ∧ GateOutcomeOf r = Outcome.Retry ⦄ := by
  unfold gate.decide.decide_red
  simp [ht, GateOutcomeOf]

theorem decide_rust_no_panic (o : Observations) : gate.decide.decide_rust o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_rust
  gate_cases

theorem decide_rust_failed (o : Observations) (hf : CheckFailed .Rust o) :
    gate.decide.decide_rust o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_rust
  gate_cases

theorem decide_rust_observe (o : Observations) :
    gate.decide.decide_rust o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_rust
  gate_cases

theorem decide_rust_success (o : Observations) :
    gate.decide.decide_rust o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .Rust o ⦄ := by
  unfold gate.decide.decide_rust
  gate_cases

theorem decide_quint_no_panic (o : Observations) : gate.decide.decide_quint o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_quint
  gate_cases

theorem decide_quint_failed (o : Observations) (hf : CheckFailed .Quint o) :
    gate.decide.decide_quint o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_quint
  gate_cases

theorem decide_quint_observe (o : Observations) :
    gate.decide.decide_quint o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_quint
  gate_cases

theorem decide_quint_success (o : Observations) :
    gate.decide.decide_quint o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .Quint o ⦄ := by
  unfold gate.decide.decide_quint
  gate_cases

theorem decide_quint_no_target (o : Observations) (ht : o.targets = some false) :
    gate.decide.decide_quint o ⦃ s => ∃ r, s = .Finish r ∧ GateOutcomeOf r = Outcome.Skipped ⦄ := by
  unfold gate.decide.decide_quint
  simp [ht, GateOutcomeOf]

theorem decide_qnt_mutants_no_panic (o : Observations) : gate.decide.decide_qnt_mutants o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_qnt_mutants
  gate_cases

theorem decide_qnt_mutants_failed (o : Observations) (hf : CheckFailed .QntMutants o) :
    gate.decide.decide_qnt_mutants o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_qnt_mutants
  gate_cases

theorem decide_qnt_mutants_observe (o : Observations) :
    gate.decide.decide_qnt_mutants o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_qnt_mutants
  gate_cases

theorem decide_qnt_mutants_success (o : Observations) :
    gate.decide.decide_qnt_mutants o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .QntMutants o ⦄ := by
  unfold gate.decide.decide_qnt_mutants
  gate_cases

theorem decide_qnt_mutants_no_target (o : Observations) (ht : o.targets = some false) :
    gate.decide.decide_qnt_mutants o ⦃ s => ∃ r, s = .Finish r ∧ GateOutcomeOf r = Outcome.Skipped ⦄ := by
  unfold gate.decide.decide_qnt_mutants
  simp [ht, GateOutcomeOf]

theorem decide_lean_no_panic (o : Observations) : gate.decide.decide_lean o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_lean
  gate_cases

theorem decide_lean_failed (o : Observations) (hf : CheckFailed .Lean o) :
    gate.decide.decide_lean o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_lean
  gate_cases

theorem decide_lean_observe (o : Observations) :
    gate.decide.decide_lean o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_lean
  gate_cases

theorem decide_lean_success (o : Observations) :
    gate.decide.decide_lean o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .Lean o ⦄ := by
  unfold gate.decide.decide_lean
  gate_cases

theorem decide_lean_no_target (o : Observations) (ht : o.targets = some false) :
    gate.decide.decide_lean o ⦃ s => ∃ r, s = .Finish r ∧ GateOutcomeOf r = Outcome.Skipped ⦄ := by
  unfold gate.decide.decide_lean
  simp [ht, GateOutcomeOf]

theorem decide_mutants_no_panic (o : Observations) : gate.decide.decide_mutants o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide_mutants
  gate_cases

theorem decide_mutants_failed (o : Observations) (hf : CheckFailed .Mutants o) :
    gate.decide.decide_mutants o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  simp only [CheckFailed] at hf
  unfold gate.decide.decide_mutants
  gate_cases

theorem decide_mutants_observe (o : Observations) :
    gate.decide.decide_mutants o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide_mutants
  gate_cases

theorem decide_mutants_success (o : Observations) :
    gate.decide.decide_mutants o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed .Mutants o ⦄ := by
  unfold gate.decide.decide_mutants
  gate_cases

theorem decide_mutants_no_target (o : Observations) (ht : o.targets = some false) :
    gate.decide.decide_mutants o ⦃ s => ∃ r, s = .Finish r ∧ GateOutcomeOf r = Outcome.Skipped ⦄ := by
  unfold gate.decide.decide_mutants
  simp [ht, GateOutcomeOf]

/-! ### `decide` の性質 -/

/-- `decide` はどの入力でも panic しない。 -/
theorem decide_no_panic (g : GateKind) (o : Observations) : gate.decide.decide g o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide
  cases g
  · exact decide_red_no_panic o
  · exact decide_rust_no_panic o
  · exact decide_quint_no_panic o
  · exact decide_qnt_mutants_no_panic o
  · exact decide_lean_no_panic o
  · exact decide_mutants_no_panic o

/-- 対象のファイルが1つも無いゲートは、red なら RETRY、rust 以外のほかのゲートなら SKIPPED で終わる。
どちらも SUCCESS ではない。

Quint: `models/tooling/gate.qnt` の `noTargetIsSkipped` -/
theorem noTargetIsSkipped (g : GateKind) (o : Observations) (hg : g ≠ .Rust) (ht : o.targets = some false) :
    gate.decide.decide g o ⦃ s => ∃ r, s = .Finish r ∧
      GateOutcomeOf r = (if g = .Red then Outcome.Retry else Outcome.Skipped) ⦄ := by
  unfold gate.decide.decide
  cases g
  · simpa using decide_red_no_target o ht
  · exact absurd rfl hg
  · simpa using decide_quint_no_target o ht
  · simpa using decide_qnt_mutants_no_target o ht
  · simpa using decide_lean_no_target o ht
  · simpa using decide_mutants_no_target o ht

/-- 検査が1つでも失敗したら、SUCCESS も PARTIAL_SUCCESS も返さない。

Quint: `models/tooling/gate.qnt` の `failedCheckNeverSucceeds` -/
theorem failedCheckNeverSucceeds (g : GateKind) (o : Observations) (hf : CheckFailed g o) :
    gate.decide.decide g o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  unfold gate.decide.decide
  cases g
  · exact decide_red_failed o hf
  · exact decide_rust_failed o hf
  · exact decide_quint_failed o hf
  · exact decide_qnt_mutants_failed o hf
  · exact decide_lean_failed o hf
  · exact decide_mutants_failed o hf

/-- 求めるのは、まだ観測していないものだけ。xtask の `cargo xtask gate` は観測を1つずつ埋めるので、ループは止まる
（`MergePr.lean` の `decide_observe_spec` と同じ形）。 -/
theorem decide_observe_spec (g : GateKind) (o : Observations) :
    gate.decide.decide g o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold gate.decide.decide
  cases g
  · exact decide_red_observe o
  · exact decide_rust_observe o
  · exact decide_quint_observe o
  · exact decide_qnt_mutants_observe o
  · exact decide_lean_observe o
  · exact decide_mutants_observe o

/-- SUCCESS は、ゲートのすべての検査が通ったときだけ返す。

Quint: `models/tooling/gate.qnt` の `successNeedsEveryCheck` -/
theorem successNeedsEveryCheck (g : GateKind) (o : Observations) :
    gate.decide.decide g o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed g o ⦄ := by
  unfold gate.decide.decide
  cases g
  · exact decide_red_success o
  · exact decide_rust_success o
  · exact decide_quint_success o
  · exact decide_qnt_mutants_success o
  · exact decide_lean_success o
  · exact decide_mutants_success o


/-! ### 標準エラーに出す量

非形式の筋: `new` は理由の行の長さを `HEADER_LIMIT`（9,799）で切り、各行の長さを `LINE_BYTES`（300）で切って配列に
書く。配列のどの要素も長さは 300 以下のまま保たれる（初めは長さ 0 の `EMPTY`、書くのは 300 以下の値だけ）。
`written` は先頭から高々 40 個（`TAIL_LINES`）の要素の長さ + 1 を、理由の行の長さ + 1 に足すので、
9,799 + 1 + 40 × 301 = 21,840 以下になる。3 × 21,840 + 15 = 65,535 ≤ 65,536。
途中の添字は、ループの条件と、`line_end` が `start` 以上で長さ以下を返すことから、範囲に収まる。 -/

open gate.stderr_plan gate.line_span

/-- `line_end` のループは panic せず、`start` 以上で、スライスの長さ以下の位置を返す。 -/
theorem line_end_loop_spec (text : Slice Std.U8) (start index : Std.Usize) (h1 : start.val ≤ index.val)
    (h2 : index.val ≤ text.length) :
    gate.bytes.line_end_loop text index ⦃ e => start.val ≤ e.val ∧ e.val ≤ text.length ⦄ := by
  unfold gate.bytes.line_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => text.length - i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val ∧ i.val ≤ text.length)
  · rintro i ⟨hi1, hi2⟩
    unfold gate.bytes.line_end_loop.body
    step*
  · exact ⟨h1, h2⟩

/-- `line_end` は panic せず、`start` 以上で、スライスの長さ以下の位置を返す。 -/
@[step]
theorem line_end_spec (text : Slice Std.U8) (start : Std.Usize) (h : start.val ≤ text.length) :
    gate.bytes.line_end text start ⦃ e => start.val ≤ e.val ∧ e.val ≤ text.length ⦄ :=
  line_end_loop_spec text start start (le_refl _) h

/-- `tail_start` のループは panic せず、`content_end` 以下の位置を返す。 -/
theorem tail_start_loop_spec (log : Slice Std.U8) (content_end newlines index : Std.Usize)
    (hce : content_end.val ≤ log.length) (hi : index.val ≤ content_end.val) (hn : newlines.val < 40) :
    gate.stderr_plan.tail_start_loop log newlines index ⦃ s => s.val ≤ content_end.val ⦄ := by
  unfold gate.stderr_plan.tail_start_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Std.Usize) => p.2.val)
    (fun (p : Std.Usize × Std.Usize) => p.2.val ≤ content_end.val ∧ p.1.val < 40)
  · rintro ⟨n, i⟩ ⟨hi', hn'⟩
    unfold gate.stderr_plan.tail_start_loop.body
    simp only [gate.stderr_plan.TAIL_LINES]
    step*
  · exact ⟨hi, hn⟩

/-- `tail_start` は panic せず、`content_end` 以下の位置を返す。 -/
@[step]
theorem tail_start_spec (log : Slice Std.U8) (content_end : Std.Usize) (hce : content_end.val ≤ log.length) :
    gate.stderr_plan.tail_start log content_end ⦃ s => s.val ≤ content_end.val ⦄ := by
  unfold gate.stderr_plan.tail_start
  dsimp only
  split
  · exfalso
    scalar_tac
  · simp only [bind_ok]
    exact tail_start_loop_spec log content_end 0#usize content_end hce (le_refl _) (by simp)

/-- 配列のどの行も、見せる長さが 300 バイト以下。 -/
def LinesBounded (a : Array LineSpan 40#usize) : Prop := ∀ x ∈ a.val, x.len.val ≤ 300

/-- `new` が作る計画の形。理由の行が `HEADER_LIMIT`（9,799）以下で、どの行も 300 バイト以下。 -/
def PlanBounded (p : StderrPlan) : Prop := p.header_len.val ≤ 9799 ∧ LinesBounded p.lines

/-- 行を書き換えても、書いた行が 300 バイト以下なら、どの行も 300 バイト以下のまま。 -/
theorem LinesBounded.set (a : Array LineSpan 40#usize) (i : Std.Usize) (v : LineSpan) (ha : LinesBounded a)
    (hv : v.len.val ≤ 300) : LinesBounded (a.set i v) := by
  intro x hx
  rcases List.mem_or_eq_of_mem_set (by simpa [Array.set] using hx) with hx | hx
  · exact ha x hx
  · rw [hx]
    exact hv

/-- 初めの配列（`EMPTY` を 40 個）は、どの行も長さ 0。 -/
theorem LinesBounded.repeat_empty : LinesBounded (Array.repeat 40#usize LineSpan.EMPTY) := by
  intro x hx
  simp [Array.repeat, LineSpan.EMPTY] at hx
  rw [hx]
  simp

/-- `new` の行のループは panic せず、どの行も 300 バイト以下のまま保つ。 -/
@[step]
theorem new_loop_spec (log : Slice Std.U8) (a : Array LineSpan 40#usize) (i content_end start : Std.Usize)
    (hce : content_end.val ≤ log.length) (hs : start.val ≤ content_end.val) (ha : LinesBounded a) :
    StderrPlan.new_loop log a i content_end start ⦃ r => LinesBounded r.1 ⦄ := by
  unfold StderrPlan.new_loop
  apply loop.spec_decr_nat (fun (p : Array LineSpan 40#usize × Std.Usize × Std.Usize) => 40 - p.2.1.val)
    (fun (p : Array LineSpan 40#usize × Std.Usize × Std.Usize) =>
      p.2.2.val ≤ content_end.val ∧ LinesBounded p.1)
  · rintro ⟨a', i', s'⟩ ⟨hs', ha'⟩
    simp only at hs' ha'
    unfold StderrPlan.new_loop.body
    simp only [TAIL_LINES, LINE_BYTES]
    split
    · step as ⟨ e, he1, he2 ⟩
      -- 行の終わりは content_end で切るので、start 以上 content_end 以下。
      have hend : ∃ e1 : Std.Usize, (if e > content_end then ok content_end else ok e) = ok e1 ∧
          s'.val ≤ e1.val ∧ e1.val ≤ content_end.val := by
        split
        · exact ⟨content_end, rfl, hs', le_refl _⟩
        · exact ⟨e, rfl, he1, by scalar_tac⟩
      obtain ⟨e1, he1eq, he1lo, he1hi⟩ := hend
      rw [he1eq, bind_ok]
      step as ⟨ len, hlen ⟩
      have hcut : ∃ c : Std.Usize, (if len > 300#usize then ok 300#usize else ok len) = ok c ∧ c.val ≤ 300 := by
        split
        · exact ⟨300#usize, rfl, by simp⟩
        · exact ⟨len, rfl, by scalar_tac⟩
      obtain ⟨c, hceq, hc⟩ := hcut
      rw [hceq, bind_ok]
      step*
      · rw [index_mut_back_post]
        exact LinesBounded.set a' i' _ ha' hc
      · refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        rw [index_mut_back_post]
        exact LinesBounded.set a' i' _ ha' hc
    · simp only [WP.spec_ok]
      exact ha'
  · exact ⟨hs, ha⟩

/-- `new` は panic せず、理由の行を 9,799 バイト以下にし、どの行も 300 バイト以下にする。 -/
@[step]
theorem new_spec (header_len : Std.Usize) (log : Slice Std.U8) :
    StderrPlan.new header_len log ⦃ p => PlanBounded p ⦄ := by
  unfold StderrPlan.new
  simp only [HEADER_LIMIT, STDERR_LIMIT, LINE_BYTES, TAIL_LINES]
  step*
  have hhead : ∃ h : Std.Usize, (if header_len > i then ok i else ok header_len) = ok h ∧ h.val ≤ 9799 := by
    split
    · exact ⟨i, rfl, by scalar_tac⟩
    · exact ⟨header_len, rfl, by scalar_tac⟩
  obtain ⟨h, hheq, hh⟩ := hhead
  rw [hheq, bind_ok]
  step as ⟨ b, hb ⟩
  split
  · simp only [WP.spec_ok]
    exact ⟨hh, LinesBounded.repeat_empty⟩
  · step*
    have hrep := LinesBounded.repeat_empty
    split
    · step*
      exact ⟨hh, by assumption⟩
    · step*
      exact ⟨hh, by assumption⟩

/-- `written` のループは panic せず、合計は 21,840 バイト以下。 -/
theorem written_loop_spec (a : Array LineSpan 40#usize) (count total index : Std.Usize) (ha : LinesBounded a)
    (hi : index.val ≤ 40) (ht : total.val ≤ 9800 + index.val * 301) :
    StderrPlan.written_loop a count total index ⦃ w => w.val ≤ 21840 ⦄ := by
  unfold StderrPlan.written_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Std.Usize) => 40 - p.2.val)
    (fun (p : Std.Usize × Std.Usize) => p.2.val ≤ 40 ∧ p.1.val ≤ 9800 + p.2.val * 301)
  · rintro ⟨t, i⟩ ⟨hi', ht'⟩
    unfold StderrPlan.written_loop.body
    simp only at hi' ht'
    simp only [TAIL_LINES]
    step*
    all_goals
      have hls : ls.len.val ≤ 300 := ha ls (by rw [ls_post]; exact List.getElem_mem _)
      scalar_tac
  · exact ⟨hi, ht⟩

/-- `new` が作った計画について、`written` は panic せず、21,840 バイト以下を返す。

前提の `PlanBounded` は、Rust の型が守る。`StderrPlan` のフィールドは非公開、`LineSpan` のフィールドは crate の中だけに
公開で、crate の外で `StderrPlan` を得る道は `new` だけなので、`written` に渡る計画は `new_spec` の結論を満たす。 -/
@[step]
theorem written_spec (p : StderrPlan) (hp : PlanBounded p) :
    StderrPlan.written p ⦃ w => w.val ≤ 21840 ⦄ := by
  obtain ⟨hh, hl⟩ := hp
  unfold StderrPlan.written
  step as ⟨ t, ht ⟩
  exact written_loop_spec p.lines p.count t 0#usize hl (by simp) (by scalar_tac)

/-- 標準エラーに書く量は、どの理由の行とログでも 21,840 バイト以下で、その3倍に標準出力の語（最長 15 バイト）を
足しても、TAKT の上限の 65,536 バイトを超えない。途中で panic しない。

Quint: `models/tooling/gate.qnt` の `stderrWithinLimit` -/
theorem stderrWithinLimit (header_len : Std.Usize) (log : Slice Std.U8) :
    (do let p ← StderrPlan.new header_len log; StderrPlan.written p) ⦃ w => 3 * w.val + 15 ≤ 65536 ⦄ := by
  step*

/-! ### バイト列を読む判断が panic しないこと

非形式の筋: どのループも、添字を1つずつ進めるか（`while index < len`）、次の行の先頭へ進める（`start = end + 1`、
`end < len`）。測度は「長さ − 添字」で、各手で減る。読む位置は、ループの条件か、`holds_range_at` が `true` のときに
返す「`at + 長さ ≤ len`」で範囲に収まる。足し算は、あふれる前に長さ以下であることを確かめてから行う。 -/

open gate.bytes gate.translate_dir gate.base_choice

/-- `holds_range_at` の比べるループは panic しない。 -/
theorem holds_range_at_loop_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8)
    (ps pe index : Std.Usize) (hpe : pe.val ≤ pattern.length) (hps : ps.val ≤ pe.val)
    (hfit : «at».val + (pe.val - ps.val) ≤ text.length) (hi : index.val ≤ pe.val - ps.val) :
    holds_range_at_loop text «at» pattern ps pe index ⦃ _ => True ⦄ := by
  unfold holds_range_at_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => pe.val - ps.val - i.val)
    (fun (i : Std.Usize) => i.val ≤ pe.val - ps.val)
  · intro i hi'
    unfold holds_range_at_loop.body
    step*
    scalar_tac
  · exact hi

/-- `holds_range_at` は panic せず、`true` なら比べた範囲が両方のスライスに収まっている。 -/
@[step]
theorem holds_range_at_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8) (ps pe : Std.Usize) :
    holds_range_at text «at» pattern ps pe ⦃ b => b = true →
      ps.val ≤ pe.val ∧ pe.val ≤ pattern.length ∧ «at».val + (pe.val - ps.val) ≤ text.length ⦄ := by
  unfold holds_range_at
  step*
  apply WP.spec_mono (holds_range_at_loop_spec text «at» pattern ps pe 0#usize (by scalar_tac) (by scalar_tac)
    (by scalar_tac) (by simp))
  intro _ _ _
  scalar_tac

/-- `holds_at` は panic せず、`true` なら `at + pattern.len ≤ text.len`。 -/
@[step]
theorem holds_at_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8) :
    holds_at text «at» pattern ⦃ b => b = true → «at».val + pattern.length ≤ text.length ⦄ := by
  unfold holds_at
  step*

/-- `line_ends_with` は panic しない。 -/
@[step]
theorem line_ends_with_spec (text : Slice Std.U8) (start «end» : Std.Usize) (suffix : Slice Std.U8) :
    line_ends_with text start «end» suffix ⦃ _ => True ⦄ := by
  unfold line_ends_with
  step*

/-- `find_byte` のループは panic せず、`end` 以下で、`index` 以上の位置を返す。 -/
theorem find_byte_loop_spec (text : Slice Std.U8) (start «end» : Std.Usize) (byte : Std.U8) (index : Std.Usize)
    (hi : start.val ≤ index.val) :
    find_byte_loop text «end» byte index ⦃ r => r.val ≤ «end».val ∧ (start.val ≤ «end».val → start.val ≤ r.val) ⦄ := by
  unfold find_byte_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => «end».val - i.val) (fun (i : Std.Usize) => start.val ≤ i.val)
  · intro i hi'
    unfold find_byte_loop.body
    step*
  · exact hi

/-- `find_byte` は panic せず、`end` 以下で、`start ≤ end` なら `start` 以上の位置を返す。 -/
@[step]
theorem find_byte_spec (text : Slice Std.U8) (start «end» : Std.Usize) (byte : Std.U8) :
    find_byte text start «end» byte ⦃ r => r.val ≤ «end».val ∧ (start.val ≤ «end».val → start.val ≤ r.val) ⦄ :=
  find_byte_loop_spec text start «end» byte start (le_refl _)

/-- `production_rust` は panic しない。 -/
@[step]
theorem production_rust_spec (changed : Slice Std.U8) (start «end» : Std.Usize) :
    gate.target_rule.production_rust changed start «end» ⦃ _ => True ⦄ := by
  unfold gate.target_rule.production_rust
  step*

/-- `dir_start` は panic せず、見つけた位置は `end` 以下。 -/
@[step]
theorem dir_start_spec (script : Slice Std.U8) (start «end» : Std.Usize) :
    dir_start script start «end» ⦃ o => ∀ d, o = some d → d.val ≤ «end».val ⦄ := by
  unfold dir_start
  step*

/-- `find` のループは panic せず、見つけた行の次の行の位置は、`from` より後で、長さ以下。 -/
theorem find_loop_spec (script : Slice Std.U8) («from» start : Std.Usize) (h : «from».val ≤ start.val) :
    TranslateDir.find_loop script start ⦃ o => ∀ d, o = some d →
      «from».val < d.next.val ∧ d.next.val ≤ script.length ⦄ := by
  unfold TranslateDir.find_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => script.length - i.val) (fun (i : Std.Usize) => «from».val ≤ i.val)
  · intro i hi
    unfold TranslateDir.find_loop.body
    dsimp only
    split
    · step as ⟨ e, he1, he2 ⟩
      split <;> step*
    · simp
  · exact h

/-- `find` は panic せず、見つけた行の次の行の位置は、`from` より後で、長さ以下。 -/
@[step]
theorem find_spec (script : Slice Std.U8) («from» : Std.Usize) :
    TranslateDir.find script «from» ⦃ o => ∀ d, o = some d → «from».val < d.next.val ∧ d.next.val ≤ script.length ⦄ :=
  find_loop_spec script «from» «from» (le_refl _)

/-- `readable` は panic しない。 -/
theorem readable_no_panic (script : Slice Std.U8) : TranslateDir.readable script ⦃ _ => True ⦄ := by
  unfold TranslateDir.readable
  step*

/-- `proofs_prefix` は panic しない。 -/
@[step]
theorem proofs_prefix_spec (changed : Slice Std.U8) (start «end» : Std.Usize) :
    gate.target_rule.proofs_prefix changed start «end» ⦃ _ => True ⦄ := by
  unfold gate.target_rule.proofs_prefix
  step*

/-- `under_translated_crate` は panic しない。 -/
@[step]
theorem under_translated_crate_spec (changed : Slice Std.U8) (start «end» : Std.Usize) (verify_lean : Slice Std.U8) :
    gate.target_rule.under_translated_crate changed start «end» verify_lean ⦃ _ => True ⦄ := by
  unfold gate.target_rule.under_translated_crate gate.target_rule.under_translated_crate_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => verify_lean.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold gate.target_rule.under_translated_crate_loop.body
    step*
  · trivial

/-- `matches` は panic しない。 -/
@[step]
theorem matches_spec (rule : TargetRule) (changed : Slice Std.U8) (start «end» : Std.Usize)
    (verify_lean : Slice Std.U8) : TargetRule.matches rule changed start «end» verify_lean ⦃ _ => True ⦄ := by
  unfold TargetRule.matches
  cases rule <;> step*

/-- `TargetRule::any` は、どの変更したファイルの一覧と `verify-lean.sh` でも panic しない。 -/
theorem any_no_panic (rule : TargetRule) (changed verify_lean : Slice Std.U8) :
    TargetRule.any rule changed verify_lean ⦃ _ => True ⦄ := by
  unfold TargetRule.any TargetRule.any_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold TargetRule.any_loop.body
    step*
  · trivial

/-- `BaseChoice::of` は panic しない。 -/
theorem base_choice_no_panic (counts : Array Std.Usize 4#usize) : BaseChoice.of counts ⦃ _ => True ⦄ := by
  unfold BaseChoice.of BaseChoice.of_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => 4 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold BaseChoice.of_loop.body
    simp only [CANDIDATE_KINDS]
    step*
  · trivial

/-- `GateKind::target_rule` は panic せず、rust だけが規則を持たない。 -/
theorem target_rule_spec (g : GateKind) :
    gate.gate_kind.GateKind.target_rule g ⦃ r => r = none ↔ g = .Rust ⦄ := by
  unfold gate.gate_kind.GateKind.target_rule
  cases g <;> simp

/-! #### red の失敗の場所の読み方 -/

open gate.failure_points

/-- `skip_spaces` は、行の終わりが長さ以下なら panic しない。 -/
@[step]
theorem skip_spaces_spec (log : Slice Std.U8) (line line_stop : Std.Usize) (h : line_stop.val ≤ log.length) :
    skip_spaces log line line_stop ⦃ _ => True ⦄ := by
  unfold skip_spaces skip_spaces_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => line_stop.val - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold skip_spaces_loop.body
    step*
  · trivial

/-- `upper_or_digit` は panic しない。 -/
@[step]
theorem upper_or_digit_spec (byte : Std.U8) : upper_or_digit byte ⦃ _ => True ⦄ := by
  unfold upper_or_digit
  step*

/-- `code_end` は panic しない。 -/
@[step]
theorem code_end_spec (log : Slice Std.U8) («from» stop : Std.Usize) : code_end log «from» stop ⦃ _ => True ⦄ := by
  unfold code_end code_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => stop.val - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold code_end_loop.body
    step*
  · trivial

/-- `error_heading` は、行の終わりが長さ以下なら panic しない。 -/
@[step]
theorem error_heading_spec (log : Slice Std.U8) (line line_stop : Std.Usize) (h : line_stop.val ≤ log.length) :
    error_heading log line line_stop ⦃ _ => True ⦄ := by
  unfold error_heading
  step*

/-- `arrow_location` は panic せず、見つけた場所は行の終わり以下。 -/
@[step]
theorem arrow_location_spec (log : Slice Std.U8) («at» line_stop : Std.Usize) :
    arrow_location log «at» line_stop ⦃ o => ∀ l, o = some l → l.val ≤ line_stop.val ⦄ := by
  unfold arrow_location
  step*

/-- `panic_location` は panic せず、見つけた場所は `at` より後で、行の終わり以下。 -/
@[step]
theorem panic_location_spec (log : Slice Std.U8) («at» line_stop : Std.Usize) :
    panic_location log «at» line_stop ⦃ o => ∀ l, o = some l → «at».val < l.val ∧ l.val ≤ line_stop.val ⦄ := by
  unfold panic_location
  step*
  -- `panicked at ` は 12 バイトなので、見つけた場所は `at` より後。
  intro l hl
  simp only [Option.some.injEq] at hl
  subst hl
  simp [PANICKED_AT] at i1_post i3_post
  scalar_tac

/-- `location_names` は panic しない。 -/
@[step]
theorem location_names_spec (log : Slice Std.U8) (location location_end : Std.Usize) (path : Slice Std.U8)
    (start «end» : Std.Usize) : location_names log location location_end path start «end» ⦃ _ => True ⦄ := by
  unfold location_names
  step*

/-- `panic_names` は panic しない。 -/
@[step]
theorem panic_names_spec (log : Slice Std.U8) (line line_stop : Std.Usize) (path : Slice Std.U8)
    (start «end» : Std.Usize) : panic_names log line line_stop path start «end» ⦃ _ => True ⦄ := by
  unfold panic_names panic_names_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => line_stop.val - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold panic_names_loop.body
    step*
  · trivial

/-- `starts_with_warning` は panic しない。 -/
@[step]
theorem starts_with_warning_spec (log : Slice Std.U8) (line : Std.Usize) :
    starts_with_warning log line ⦃ _ => True ⦄ := by
  unfold starts_with_warning
  step*

/-- `log_names_file` は panic しない。 -/
@[step]
theorem log_names_file_spec (log path : Slice Std.U8) (start «end» : Std.Usize) :
    log_names_file log path start «end» ⦃ _ => True ⦄ := by
  unfold log_names_file log_names_file_loop
  apply loop.spec_decr_nat (fun (p : Bool × Std.Usize) => log.length - p.2.val) (fun (_ : Bool × Std.Usize) => True)
  · rintro ⟨e, l⟩ _
    unfold log_names_file_loop.body
    step*
  · trivial

/-- `log_contains` は panic しない。 -/
@[step]
theorem log_contains_spec (log text : Slice Std.U8) (start «end» : Std.Usize) :
    log_contains log text start «end» ⦃ _ => True ⦄ := by
  unfold log_contains log_contains_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => log.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold log_contains_loop.body
    step*
  · trivial

/-- `base_name_start` は、行の終わりが長さ以下なら panic しない。 -/
@[step]
theorem base_name_start_spec (text : Slice Std.U8) (start «end» : Std.Usize) (h : «end».val ≤ text.length) :
    base_name_start text start «end» ⦃ _ => True ⦄ := by
  unfold base_name_start base_name_start_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => i.val) (fun (i : Std.Usize) => i.val ≤ text.length)
  · intro i hi
    unfold base_name_start_loop.body
    step*
  · exact h

/-- `ends_with_rs` と `ends_with_qnt` は panic しない。 -/
@[step]
theorem ends_with_rs_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    ends_with_rs text start «end» ⦃ _ => True ⦄ := by
  unfold ends_with_rs
  step*

@[step]
theorem ends_with_qnt_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    ends_with_qnt text start «end» ⦃ _ => True ⦄ := by
  unfold ends_with_qnt
  step*

/-- `failure_points_at_change` は、どのログと変更したファイルの一覧でも panic しない。 -/
theorem failure_points_no_panic (log changed : Slice Std.U8) :
    failure_points_at_change log changed ⦃ _ => True ⦄ := by
  unfold failure_points_at_change failure_points_at_change_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold failure_points_at_change_loop.body
    step*
  · trivial

/-! ### バイト列判断の規則述語と同値証明

Rust の関数や定数を参照せずに、ASCII バイト列と規則述語をここに直接書き、`TranslateDir::find` /
`TranslateDir::readable`、`TargetRule::any`、`failure_points_at_change` がそれぞれ仕様の述語と
同値であることを示す。Rust 側の定数や条件を壊すと証明が落ちる。 -/

section ByteEquivalence

/-- `.rs` -/
def RsBytes : List Std.U8 := [46#u8, 114#u8, 115#u8]

/-- `.qnt` -/
def QntBytes : List Std.U8 := [46#u8, 113#u8, 110#u8, 116#u8]

/-- `verification/lean/` -/
def LeanProofsBytes : List Std.U8 :=
  [118#u8, 101#u8, 114#u8, 105#u8, 102#u8, 105#u8, 99#u8, 97#u8, 116#u8,
   105#u8, 111#u8, 110#u8, 47#u8, 108#u8, 101#u8, 97#u8, 110#u8, 47#u8]

/-- `crates/` -/
def CratesBytes : List Std.U8 := [99#u8, 114#u8, 97#u8, 116#u8, 101#u8, 115#u8, 47#u8]

/-- `/src/` -/
def SrcBytes : List Std.U8 := [47#u8, 115#u8, 114#u8, 99#u8, 47#u8]

/-- `  translate ` -/
def TranslateBytes : List Std.U8 :=
  [32#u8, 32#u8, 116#u8, 114#u8, 97#u8, 110#u8, 115#u8, 108#u8, 97#u8,
   116#u8, 101#u8, 32#u8]

/-- `error` -/
def ErrorBytes : List Std.U8 := [101#u8, 114#u8, 114#u8, 111#u8, 114#u8]

/-- `warning` -/
def WarningBytes : List Std.U8 := [119#u8, 97#u8, 114#u8, 110#u8, 105#u8, 110#u8, 103#u8]

/-- `--> ` -/
def ArrowBytes : List Std.U8 := [45#u8, 45#u8, 62#u8, 32#u8]

/-- `panicked at ` -/
def PanickedAtBytes : List Std.U8 :=
  [112#u8, 97#u8, 110#u8, 105#u8, 99#u8, 107#u8, 101#u8, 100#u8, 32#u8,
   97#u8, 116#u8, 32#u8]

/-! #### 共通のバイト列・行述語 -/

/-- `stop` は `text` の位置 `start` から始まる行の終端（次の `\n`、無ければ `text.length`）。 -/
def IsLineEnd (text : List Std.U8) (start stop : Nat) : Prop :=
  start ≤ stop ∧ stop ≤ text.length ∧
  (∀ j (hj : j < text.length), start ≤ j → j < stop → text[j] ≠ 10#u8) ∧
  (∀ h : stop < text.length, text[stop] = 10#u8)

/-- `s` は位置 `from_` 以降の行の先頭（`from_` 自身か、直前が `\n`）。 -/
def IsLineStartFrom (text : List Std.U8) (from_ s : Nat) : Prop :=
  from_ ≤ s ∧ (s = from_ ∨ ∃ h : s - 1 < text.length, 0 < s ∧ text[s - 1] = 10#u8)

/-- `(s, e)` は `text` の位置 `from_` 以降に現れる行。 -/
def IsLineFrom (text : List Std.U8) (from_ s e : Nat) : Prop :=
  s < text.length ∧ IsLineStartFrom text from_ s ∧ IsLineEnd text s e

/-- `(s, e)` は `text` 先頭から見た行。 -/
def IsLine (text : List Std.U8) (s e : Nat) : Prop :=
  IsLineFrom text 0 s e

/-- `text` の位置 `at_` に `pattern[ps..pe]` がそのまま並ぶ。 -/
def HoldsRangeAt (text : List Std.U8) (at_ : Nat) (pattern : List Std.U8) (ps pe : Nat) : Prop :=
  ps ≤ pe ∧ pe ≤ pattern.length ∧ at_ + (pe - ps) ≤ text.length ∧
  ∀ i (ht : at_ + i < text.length) (hp : ps + i < pattern.length),
    i < pe - ps → text[at_ + i] = pattern[ps + i]

/-- `text` の位置 `at_` に `pattern` 全体がそのまま並ぶ。 -/
def HoldsAt (text : List Std.U8) (at_ : Nat) (pattern : List Std.U8) : Prop :=
  HoldsRangeAt text at_ pattern 0 pattern.length

/-- 行 `text[start..stop]` の末尾が `suffix` に一致する。 -/
def LineEndsWith (text : List Std.U8) (start stop : Nat) (suffix : List Std.U8) : Prop :=
  start ≤ stop ∧ suffix.length ≤ stop - start ∧ HoldsAt text (stop - suffix.length) suffix

/-- `pos` は `text[start..stop]` の中で最初の `byte` の位置、無ければ `stop`。 -/
def IsFirstByte (text : List Std.U8) (start stop : Nat) (byte : Std.U8) (pos : Nat) : Prop :=
  pos ≤ stop ∧ (start ≤ stop → start ≤ pos) ∧ (stop < start → pos = stop) ∧
  (∀ j (hj : j < text.length), start ≤ j → j < pos → text[j] ≠ byte) ∧
  (pos < stop → ∃ h : pos < text.length, text[pos] = byte) ∧
  (pos = stop → ∀ j (hj : j < text.length), start ≤ j → j < stop → text[j] ≠ byte)

theorem IsLineEnd.unique {text : List Std.U8} {start e1 e2 : Nat}
    (h1 : IsLineEnd text start e1) (h2 : IsLineEnd text start e2) : e1 = e2 := by
  by_cases hlt : e1 < e2
  · have he1 : e1 < text.length := Nat.lt_of_lt_of_le hlt h2.2.1
    exact False.elim (h2.2.2.1 e1 he1 h1.1 hlt (h1.2.2.2 he1))
  · by_cases hgt : e2 < e1
    · have he2 : e2 < text.length := Nat.lt_of_lt_of_le hgt h1.2.1
      exact False.elim (h1.2.2.1 e2 he2 h2.1 hgt (h2.2.2.2 he2))
    · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)

theorem IsFirstByte.unique {text : List Std.U8} {start stop : Nat} {byte : Std.U8} {p1 p2 : Nat}
    (h1 : IsFirstByte text start stop byte p1) (h2 : IsFirstByte text start stop byte p2) : p1 = p2 := by
  by_cases hss : start ≤ stop
  · by_cases hlt : p1 < p2
    · have hp1_stop : p1 < stop := Nat.lt_of_lt_of_le hlt h2.1
      obtain ⟨hp1_len, hp1_eq⟩ := h1.2.2.2.2.1 hp1_stop
      exact False.elim (h2.2.2.2.1 p1 hp1_len (h1.2.1 hss) hlt hp1_eq)
    · by_cases hgt : p2 < p1
      · have hp2_stop : p2 < stop := Nat.lt_of_lt_of_le hgt h1.1
        obtain ⟨hp2_len, hp2_eq⟩ := h2.2.2.2.2.1 hp2_stop
        exact False.elim (h1.2.2.2.1 p2 hp2_len (h2.2.1 hss) hgt hp2_eq)
      · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)
  · have hgt : stop < start := Nat.lt_of_not_ge hss
    rw [h1.2.2.1 hgt, h2.2.2.1 hgt]

theorem IsLineFrom.head {text : List Std.U8} {from_ e : Nat}
    (hfrom : from_ < text.length) (he : IsLineEnd text from_ e) :
    IsLineFrom text from_ from_ e :=
  ⟨hfrom, ⟨Nat.le_refl _, Or.inl rfl⟩, he⟩

theorem IsLineFrom.of_tail {text : List Std.U8} {from_ e s' e' : Nat}
    (he : IsLineEnd text from_ e) (hlt : e < text.length)
    (htail : IsLineFrom text (e + 1) s' e') :
    IsLineFrom text from_ s' e' := by
  refine ⟨htail.1, ⟨Nat.le_trans he.1 (Nat.le_trans (Nat.le_succ e) htail.2.1.1), ?_⟩, htail.2.2⟩
  rcases htail.2.1.2 with rfl | ⟨hprev, hpos, hnl⟩
  · exact Or.inr ⟨hlt, Nat.succ_pos e, he.2.2.2 hlt⟩
  · exact Or.inr ⟨hprev, hpos, hnl⟩

theorem IsLineFrom.tail_of_gt {text : List Std.U8} {from_ e s' e' : Nat}
    (he : IsLineEnd text from_ e) (h : IsLineFrom text from_ s' e') (hgt : from_ < s') :
    e < text.length ∧ IsLineFrom text (e + 1) s' e' := by
  rcases h.2.1.2 with rfl | ⟨hprev, hpos, hnl⟩
  · exact False.elim (Nat.lt_irrefl _ hgt)
  · have he_le_prev : e ≤ s' - 1 := by
      by_contra hnot
      have hlt' : s' - 1 < e := Nat.lt_of_not_ge hnot
      have hge' : from_ ≤ s' - 1 := Nat.le_sub_one_of_lt hgt
      exact he.2.2.1 (s' - 1) hprev hge' hlt' hnl
    have he_lt_len : e < text.length := Nat.lt_of_le_of_lt he_le_prev hprev
    have he1_le : e + 1 ≤ s' := by scalar_tac
    exact ⟨he_lt_len, ⟨h.1, ⟨he1_le, Or.inr ⟨hprev, hpos, hnl⟩⟩, h.2.2⟩⟩

theorem IsLineFrom.not_gt_of_end_ge {text : List Std.U8} {from_ e s' e' : Nat}
    (he : IsLineEnd text from_ e) (hge : text.length ≤ e)
    (h : IsLineFrom text from_ s' e') : s' = from_ ∧ e' = e := by
  by_cases hgt : from_ < s'
  · have ⟨hlt, _⟩ := IsLineFrom.tail_of_gt he h hgt
    exact False.elim (Nat.not_lt_of_ge hge hlt)
  · have hseq : s' = from_ := Nat.le_antisymm (Nat.le_of_not_lt hgt) h.2.1.1
    subst hseq
    exact ⟨rfl, IsLineEnd.unique h.2.2 he⟩

theorem IsLineFrom.mono {text : List Std.U8} {a b s e : Nat}
    (hab : a ≤ b) (hb_start : IsLineStartFrom text a b)
    (h : IsLineFrom text b s e) : IsLineFrom text a s e := by
  refine ⟨h.1, ⟨Nat.le_trans hab h.2.1.1, ?_⟩, h.2.2⟩
  rcases h.2.1.2 with rfl | hnl
  · exact hb_start.2
  · exact Or.inr hnl

/-! #### `gate::bytes` の同値仕様 -/

theorem line_end_loop_exact_spec (text : Slice Std.U8) (start index : Std.Usize)
    (h1 : start.val ≤ index.val) (h2 : index.val ≤ text.length)
    (hpre : ∀ j (hj : j < text.length), start.val ≤ j → j < index.val → text.val[j] ≠ 10#u8) :
    gate.bytes.line_end_loop text index ⦃ e => IsLineEnd text.val start.val e.val ⦄ := by
  unfold gate.bytes.line_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => text.length - i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val ∧ i.val ≤ text.length ∧
      ∀ j (hj : j < text.length), start.val ≤ j → j < i.val → text.val[j] ≠ 10#u8)
  · rintro i ⟨hi1, hi2, hipre⟩
    unfold gate.bytes.line_end_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ b, hb ⟩
      split
      · rename_i hnl
        simp only [WP.spec_ok]
        refine ⟨hi1, hi2, hipre, ?_⟩
        intro _
        rw [← hb]
        exact hnl
      · rename_i hnnl
        step as ⟨ i1, hi1' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hsj hji
        by_cases hjlt : j < i.val
        · exact hipre j hj hsj hjlt
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hb]
          exact hnnl
    · rename_i hge
      simp only [WP.spec_ok]
      have hlen_eq : i.val = text.length := by scalar_tac
      refine ⟨by scalar_tac, Nat.le_refl _, ?_, ?_⟩
      · intro j hj hsj hjlen
        exact hipre j hj hsj (by scalar_tac)
      · intro hlt
        exact False.elim (Nat.lt_irrefl _ hlt)
  · exact ⟨h1, h2, hpre⟩

theorem line_end_exact_spec (text : Slice Std.U8) (start : Std.Usize) (h : start.val ≤ text.length) :
    gate.bytes.line_end text start ⦃ e => IsLineEnd text.val start.val e.val ⦄ :=
  line_end_loop_exact_spec text start start (Nat.le_refl _) h
    (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

theorem holds_range_at_loop_exact_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8)
    (ps pe index : Std.Usize) (hps : ps.val ≤ pe.val) (hpe : pe.val ≤ pattern.length)
    (hfit : «at».val + (pe.val - ps.val) ≤ text.length) (hi : index.val ≤ pe.val - ps.val)
    (hpre : ∀ k (ht : «at».val + k < text.length) (hp : ps.val + k < pattern.length),
      k < index.val → text.val[«at».val + k] = pattern.val[ps.val + k]) :
    holds_range_at_loop text «at» pattern ps pe index ⦃ b =>
      b = true ↔ HoldsRangeAt text.val «at».val pattern.val ps.val pe.val ⦄ := by
  unfold holds_range_at_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => pe.val - ps.val - i.val)
    (fun (i : Std.Usize) => i.val ≤ pe.val - ps.val ∧
      ∀ k (ht : «at».val + k < text.length) (hp : ps.val + k < pattern.length),
        k < i.val → text.val[«at».val + k] = pattern.val[ps.val + k])
  · rintro i ⟨hi', hipre⟩
    unfold holds_range_at_loop.body
    step as ⟨ diff, hdiff ⟩
    split
    · rename_i hlt
      step as ⟨ ti, hti ⟩
      step as ⟨ tb, htb ⟩
      step as ⟨ pi, hpi ⟩
      step as ⟨ pb, hpb ⟩
      split
      · rename_i hne
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro hholds
        have heq := hholds.2.2.2 i.val (by scalar_tac) (by scalar_tac) (by scalar_tac)
        have htb' : tb = text.val[«at».val + i.val]'(by scalar_tac) := by
          simpa [hti] using htb
        have hpb' : pb = pattern.val[ps.val + i.val]'(by scalar_tac) := by
          simpa [hpi] using hpb
        have hbe : tb = pb := htb'.trans (heq.trans hpb'.symm)
        simp only [bne_iff_ne] at hne
        exact hne hbe
      · rename_i heq_neg
        simp only [bne_iff_ne, Decidable.not_not] at heq_neg
        step as ⟨ i1, hi1 ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro k ht hp hk
        by_cases hklt : k < i.val
        · exact hipre k ht hp hklt
        · have hkeq : k = i.val := by scalar_tac
          subst hkeq
          have htb' : tb = text.val[«at».val + i.val]'(by scalar_tac) := by
            simpa [hti] using htb
          have hpb' : pb = pattern.val[ps.val + i.val]'(by scalar_tac) := by
            simpa [hpi] using hpb
          rw [← htb', ← hpb']
          exact heq_neg
    · rename_i hge
      simp only [WP.spec_ok, true_iff]
      refine ⟨hps, hpe, hfit, ?_⟩
      intro k ht hp hk
      exact hipre k ht hp (by scalar_tac)
  · exact ⟨hi, hpre⟩

theorem holds_range_at_exact_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8)
    (ps pe : Std.Usize) :
    holds_range_at text «at» pattern ps pe ⦃ b =>
      b = true ↔ HoldsRangeAt text.val «at».val pattern.val ps.val pe.val ⦄ := by
  unfold holds_range_at
  dsimp only
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; exact absurd h.2.1 (by scalar_tac)
  · split
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro h; exact absurd h.1 (by scalar_tac)
    · split
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro h; exact absurd h.2.2.1 (by scalar_tac)
      · step as ⟨ rem, hrem ⟩
        step as ⟨ len, hlen ⟩
        split
        · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro h; exact absurd h.2.2.1 (by scalar_tac)
        · exact holds_range_at_loop_exact_spec text «at» pattern ps pe 0#usize
            (by scalar_tac) (by scalar_tac) (by scalar_tac) (by simp)
            (fun _ _ _ hk => False.elim (Nat.not_lt_zero _ hk))

theorem holds_at_exact_spec (text : Slice Std.U8) («at» : Std.Usize) (pattern : Slice Std.U8) :
    holds_at text «at» pattern ⦃ b => b = true ↔ HoldsAt text.val «at».val pattern.val ⦄ := by
  unfold holds_at HoldsAt
  dsimp only
  exact holds_range_at_exact_spec text «at» pattern 0#usize (Slice.len pattern)

theorem line_ends_with_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) (suffix : Slice Std.U8) :
    line_ends_with text start «end» suffix ⦃ b =>
      b = true ↔ LineEndsWith text.val start.val «end».val suffix.val ⦄ := by
  unfold line_ends_with LineEndsWith
  dsimp only
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; exact absurd h.1 (by scalar_tac)
  · step as ⟨ d, hd ⟩
    split
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro h; exact absurd h.2.1 (by scalar_tac)
    · step as ⟨ pos, hpos ⟩
      apply WP.spec_mono (holds_at_exact_spec text pos suffix)
      intro b hb
      rw [hb, hpos]
      constructor
      · intro hholds; exact ⟨by scalar_tac, by scalar_tac, hholds⟩
      · intro ⟨_, _, hholds⟩; exact hholds

theorem find_byte_loop_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) (byte : Std.U8)
    (index : Std.Usize) (hi : start.val ≤ index.val)
    (hle : start.val ≤ «end».val → index.val ≤ «end».val)
    (hpre : ∀ j (hj : j < text.length), start.val ≤ j → j < index.val → text.val[j] ≠ byte) :
    find_byte_loop text «end» byte index ⦃ r =>
      IsFirstByte text.val start.val «end».val byte r.val ⦄ := by
  unfold find_byte_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => «end».val - i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val ∧ (start.val ≤ «end».val → i.val ≤ «end».val) ∧
      ∀ j (hj : j < text.length), start.val ≤ j → j < i.val → text.val[j] ≠ byte)
  · rintro i ⟨hi1, hi2, hipre⟩
    unfold find_byte_loop.body
    dsimp only
    split
    · rename_i hlt_end
      split
      · rename_i hlt_len
        step as ⟨ b, hb ⟩
        split
        · rename_i heq
          simp only [WP.spec_ok]
          refine ⟨by scalar_tac, fun _ => hi1, fun hgt => False.elim (by scalar_tac), hipre, ?_, ?_⟩
          · intro _
            refine ⟨by scalar_tac, ?_⟩
            rw [← hb]; exact heq
          · intro hEq
            exact False.elim (by scalar_tac)
        · rename_i hne
          step as ⟨ i1, hi1' ⟩
          refine ⟨by scalar_tac, fun _ => by scalar_tac, ?_, by scalar_tac⟩
          intro j hj hsj hji
          by_cases hjlt : j < i.val
          · exact hipre j hj hsj hjlt
          · have hjeq : j = i.val := by scalar_tac
            subst hjeq
            rw [← hb]; exact hne
      · rename_i hge_len
        simp only [WP.spec_ok]
        refine ⟨Nat.le_refl _, fun h => h, fun _ => rfl, ?_, fun h => False.elim (Nat.lt_irrefl _ h), ?_⟩
        · intro j hj hsj _
          exact hipre j hj hsj (by scalar_tac)
        · intro _ j hj hsj _
          exact hipre j hj hsj (by scalar_tac)
    · rename_i hge_end
      simp only [WP.spec_ok]
      refine ⟨Nat.le_refl _, fun h => h, fun _ => rfl, ?_, fun h => False.elim (Nat.lt_irrefl _ h), ?_⟩
      · intro j hj hsj hjend
        exact hipre j hj hsj (by scalar_tac)
      · intro _ j hj hsj hjend
        exact hipre j hj hsj (by scalar_tac)
  · exact ⟨hi, hle, hpre⟩

theorem find_byte_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) (byte : Std.U8) :
    find_byte text start «end» byte ⦃ r => IsFirstByte text.val start.val «end».val byte r.val ⦄ :=
  find_byte_loop_exact_spec text start «end» byte start (Nat.le_refl _) (fun h => h)
    (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

/-! #### 1. `TranslateDir::find` と `TranslateDir::readable` の同値証明 -/

private theorem translate_bytes_eq : gate.translate_dir.TRANSLATE.val = TranslateBytes := by
  simp [gate.translate_dir.TRANSLATE, TranslateBytes]

/-- 行 `script[s..e]` が `  translate <dir> ...` に合い、`<dir>` が `[ds..de]` である。 -/
def IsTranslateLine (script : List Std.U8) (s e ds de : Nat) : Prop :=
  HoldsAt script s TranslateBytes ∧
  ds = s + TranslateBytes.length ∧
  ds ≤ e ∧
  IsFirstByte script ds e 32#u8 de ∧
  de < e

/-- 行 `script[s..e]` が `  translate <dir> ...` の形をしている。 -/
def HasTranslateLine (script : List Std.U8) (s e : Nat) : Prop :=
  ∃ ds de, IsTranslateLine script s e ds de

/-- `d` は位置 `from_` 以降で見つかる最初の `  translate <dir> ...` 行の結果である。 -/
def IsFirstTranslateDir (script : List Std.U8) (from_ : Nat) (d : TranslateDir) : Prop :=
  ∃ s e,
    IsLineFrom script from_ s e ∧
    IsTranslateLine script s e d.start.val d.end.val ∧
    d.next.val = (if e < script.length then e + 1 else e) ∧
    ∀ s' e', IsLineFrom script from_ s' e' → s' < s → ¬ HasTranslateLine script s' e'

/-- `sed -n 's|^  translate \([^ ]*\) .*|\1|p'` が空行 1 行以外を出力する（空でない `<dir>` を持つ行があるか、
`translate` 行が 2 行以上ある）。 -/
def ReadableTranslateScript (script : List Std.U8) : Prop :=
  (∃ s e ds de, IsLine script s e ∧ IsTranslateLine script s e ds de ∧ ds < de) ∨
  (∃ s1 e1 s2 e2, IsLine script s1 e1 ∧ HasTranslateLine script s1 e1 ∧
    IsLine script s2 e2 ∧ HasTranslateLine script s2 e2 ∧ s1 < s2)

theorem IsTranslateLine.unique {script : List Std.U8} {s e ds1 de1 ds2 de2 : Nat}
    (h1 : IsTranslateLine script s e ds1 de1) (h2 : IsTranslateLine script s e ds2 de2) :
    ds1 = ds2 ∧ de1 = de2 := by
  have hds : ds1 = ds2 := by rw [h1.2.1, h2.2.1]
  subst hds
  exact ⟨rfl, IsFirstByte.unique h1.2.2.2.1 h2.2.2.2.1⟩

private theorem translate_bytes_len :
    (Slice.len gate.translate_dir.TRANSLATE).val = TranslateBytes.length := by
  unfold Slice.len
  exact congrArg List.length translate_bytes_eq

theorem dir_start_exact_spec (script : Slice Std.U8) (start «end» : Std.Usize) :
    dir_start script start «end» ⦃ o =>
      match o with
      | some d => HoldsAt script.val start.val TranslateBytes ∧
          d.val = start.val + TranslateBytes.length ∧ d.val ≤ «end».val
      | none => ¬ (HoldsAt script.val start.val TranslateBytes ∧
          start.val + TranslateBytes.length ≤ «end».val) ⦄ := by
  unfold dir_start
  apply WP.spec_bind (holds_at_exact_spec script start gate.translate_dir.TRANSLATE)
  intro b hb
  rw [translate_bytes_eq] at hb
  dsimp only
  split
  · rename_i hbtrue
    have hholds : HoldsAt script.val start.val TranslateBytes := hb.mp hbtrue
    have hfit : start.val + TranslateBytes.length ≤ script.length :=
      Nat.sub_zero TranslateBytes.length ▸ hholds.2.2.1
    have hlen_eq : (Slice.len gate.translate_dir.TRANSLATE).val = TranslateBytes.length :=
      translate_bytes_len
    step as ⟨ i1, hi1 ⟩
    split
    · step as ⟨ i3, hi3 ⟩
      exact ⟨hholds, by scalar_tac, by scalar_tac⟩
    · simp only [WP.spec_ok]
      intro ⟨_, hle⟩
      exact absurd hle (by scalar_tac)
  · rename_i hbfalse
    simp only [WP.spec_ok]
    intro ⟨hholds, _⟩
    exact hbfalse (hb.mpr hholds)

theorem find_loop_exact_spec (script : Slice Std.U8) («from» start : Std.Usize)
    (hfs : «from».val ≤ start.val)
    (hstart : start.val < script.length → IsLineStartFrom script.val «from».val start.val)
    (hpre : ∀ s' e', IsLineFrom script.val «from».val s' e' → s' < start.val →
      ¬ HasTranslateLine script.val s' e') :
    TranslateDir.find_loop script start ⦃ o =>
      match o with
      | some d => IsFirstTranslateDir script.val «from».val d
      | none => ∀ s e, IsLineFrom script.val «from».val s e → ¬ HasTranslateLine script.val s e ⦄ := by
  unfold TranslateDir.find_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => script.length - i.val)
    (fun (i : Std.Usize) => «from».val ≤ i.val ∧
      (i.val < script.length → IsLineStartFrom script.val «from».val i.val) ∧
      ∀ s' e', IsLineFrom script.val «from».val s' e' → s' < i.val →
        ¬ HasTranslateLine script.val s' e')
  · rintro i ⟨hfi, histart, hipre⟩
    unfold TranslateDir.find_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < script.length := by scalar_tac
      have hile : i.val ≤ script.length := Nat.le_of_lt hilt
      have hisf : IsLineStartFrom script.val «from».val i.val := histart hilt
      apply WP.spec_bind (line_end_exact_spec script i hile)
      intro «end» hend
      have hline_i : IsLineFrom script.val «from».val i.val «end».val :=
        ⟨hilt, hisf, hend⟩
      have hnext : (if «end» < Slice.len script then «end» + 1#usize else ok «end») ⦃ nxt =>
          nxt.val = (if «end».val < script.length then «end».val + 1 else «end».val) ⦄ := by
        split
        · rename_i helt
          have : «end».val < script.length := by scalar_tac
          step as ⟨ r, hr ⟩
          rw [ite_eq_left (by scalar_tac)]
          exact hr
        · rename_i hege
          simp only [WP.spec_ok]
          rw [ite_eq_right (by scalar_tac)]
      apply WP.spec_bind hnext
      intro nxt hnxt_val
      have hstep_inv : ∀ (hnot : ¬ HasTranslateLine script.val i.val «end».val),
          («from».val ≤ nxt.val ∧
            (nxt.val < script.length → IsLineStartFrom script.val «from».val nxt.val) ∧
            ∀ s' e', IsLineFrom script.val «from».val s' e' → s' < nxt.val →
              ¬ HasTranslateLine script.val s' e') ∧
          script.length - nxt.val < script.length - i.val := by
        intro hnot
        by_cases helt : «end».val < script.length
        · have hnxt_e1 : nxt.val = «end».val + 1 := by rw [hnxt_val, ite_eq_left helt]
          have hfi_nxt : «from».val ≤ nxt.val :=
            Nat.le_trans hfi (Nat.le_trans hend.1 (hnxt_e1 ▸ Nat.le_succ _))
          refine ⟨⟨hfi_nxt, ?_, ?_⟩, ?_⟩
          · intro _
            refine ⟨hfi_nxt, Or.inr ?_⟩
            rw [hnxt_e1]
            exact ⟨helt, Nat.succ_pos _, hend.2.2.2 helt⟩
          · intro s' e' hs' hs'_lt
            by_cases hlt_i : s' < i.val
            · exact hipre s' e' hs' hlt_i
            · have hi_le_s' : i.val ≤ s' := Nat.le_of_not_lt hlt_i
              by_cases heq_i : s' = i.val
              · subst heq_i
                have heq_e : e' = «end».val := IsLineEnd.unique hs'.2.2 hend
                subst heq_e
                exact hnot
              · have hi_lt_s' : i.val < s' := Nat.lt_of_le_of_ne hi_le_s' (Ne.symm heq_i)
                have hs'_from_i : IsLineFrom script.val i.val s' e' := by
                  rcases hs'.2.1.2 with rfl | hnl
                  · exact False.elim (Nat.not_lt_of_ge hfi hi_lt_s')
                  · exact ⟨hs'.1, ⟨hi_le_s', Or.inr hnl⟩, hs'.2.2⟩
                have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hend hs'_from_i hi_lt_s'
                exact False.elim (Nat.not_lt_of_ge htail.2.1.1 (hnxt_e1 ▸ hs'_lt))
          · exact Nat.sub_lt_sub_left hilt (Nat.lt_of_le_of_lt hend.1 (hnxt_e1 ▸ Nat.lt_succ_self _))
        · have hnxt_e : nxt.val = «end».val := by rw [hnxt_val, ite_eq_right helt]
          have hge_len : script.length ≤ «end».val := Nat.le_of_not_lt helt
          have hend_eq_len : «end».val = script.length := Nat.le_antisymm hend.2.1 hge_len
          have hfi_nxt : «from».val ≤ nxt.val :=
            Nat.le_trans hfi (hnxt_e ▸ hend.1)
          refine ⟨⟨hfi_nxt, ?_, ?_⟩, ?_⟩
          · intro hnxt_lt
            have hlt_len : script.length < script.length := by
              rw [hnxt_e, hend_eq_len] at hnxt_lt
              exact hnxt_lt
            exact False.elim (Nat.lt_irrefl _ hlt_len)
          · intro s' e' hs' hs'_lt
            by_cases hlt_i : s' < i.val
            · exact hipre s' e' hs' hlt_i
            · have hi_le_s' : i.val ≤ s' := Nat.le_of_not_lt hlt_i
              by_cases heq_i : s' = i.val
              · subst heq_i
                have heq_e : e' = «end».val := IsLineEnd.unique hs'.2.2 hend
                subst heq_e
                exact hnot
              · have hi_lt_s' : i.val < s' := Nat.lt_of_le_of_ne hi_le_s' (Ne.symm heq_i)
                have hs'_from_i : IsLineFrom script.val i.val s' e' := by
                  rcases hs'.2.1.2 with rfl | hnl
                  · exact False.elim (Nat.not_lt_of_ge hfi hi_lt_s')
                  · exact ⟨hs'.1, ⟨hi_le_s', Or.inr hnl⟩, hs'.2.2⟩
                have ⟨helt', _⟩ := IsLineFrom.tail_of_gt hend hs'_from_i hi_lt_s'
                exact False.elim (helt helt')
          · exact Nat.sub_lt_sub_left hilt (hnxt_e ▸ hend_eq_len ▸ hilt)
      apply WP.spec_bind (dir_start_exact_spec script i «end»)
      intro o ho
      cases o with
      | none =>
        simp only [WP.spec_ok]
        apply hstep_inv
        rintro ⟨ds, de, htr⟩
        exact ho ⟨htr.1, by rw [← htr.2.1]; exact htr.2.2.1⟩
      | some ds =>
        apply WP.spec_bind (find_byte_exact_spec script ds «end» 32#u8)
        intro de hde
        split
        · rename_i hde_lt
          simp only [WP.spec_ok]
          refine ⟨i.val, «end».val, hline_i, ⟨ho.1, ho.2.1, ho.2.2, hde, by scalar_tac⟩, hnxt_val, hipre⟩
        · rename_i hde_ge
          simp only [WP.spec_ok]
          apply hstep_inv
          rintro ⟨ds', de', htr⟩
          have hds_eq : ds.val = ds' := by rw [ho.2.1, htr.2.1]
          rw [hds_eq] at hde
          have hde_eq : de.val = de' := IsFirstByte.unique hde htr.2.2.2.1
          exact hde_ge (by have := htr.2.2.2.2; scalar_tac)
    · rename_i hge
      simp only [WP.spec_ok]
      intro s e hs
      exact hipre s e hs (Nat.lt_of_lt_of_le hs.1 (by scalar_tac))
  · exact ⟨hfs, hstart, hpre⟩

/-- `TranslateDir::find` は、位置 `from` 以降で最初の `  translate <dir> ...` 行を返し、無ければ `none` を返す。 -/
theorem TranslateDir.find_equiv_spec (script : Slice Std.U8) («from» : Std.Usize) :
    TranslateDir.find script «from» ⦃ o =>
      match o with
      | some d => IsFirstTranslateDir script.val «from».val d
      | none => ∀ s e, IsLineFrom script.val «from».val s e → ¬ HasTranslateLine script.val s e ⦄ :=
  find_loop_exact_spec script «from» «from» (Nat.le_refl _)
    (fun _ => ⟨Nat.le_refl _, Or.inl rfl⟩)
    (fun _ _ hs hlt => False.elim (Nat.not_lt_of_ge hs.2.1.1 hlt))

/-- `TranslateDir::readable` は、`ReadableTranslateScript` と同値な真偽値を返す。 -/
theorem TranslateDir.readable_spec (script : Slice Std.U8) :
    TranslateDir.readable script ⦃ b => b = true ↔ ReadableTranslateScript script.val ⦄ := by
  unfold TranslateDir.readable
  apply WP.spec_bind (TranslateDir.find_equiv_spec script 0#usize)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro (⟨s, e, ds, de, hline, htr, _⟩ | ⟨s1, e1, _, _, hline, htr, _, _, _⟩)
    · exact ho s e hline ⟨ds, de, htr⟩
    · exact ho s1 e1 hline htr
  | some first =>
    obtain ⟨s1, e1, hline1, htr1, hnext1, hmin1⟩ := ho
    dsimp only
    split
    · rename_i hgt
      simp only [WP.spec_ok, true_iff]
      exact Or.inl ⟨s1, e1, first.start.val, first.end.val, hline1, htr1, by scalar_tac⟩
    · rename_i hle
      apply WP.spec_bind (TranslateDir.find_equiv_spec script first.next)
      intro o2 ho2
      simp only [WP.spec_ok]
      cases o2 with
      | some second =>
        obtain ⟨s2, e2, hline2, htr2, _, _⟩ := ho2
        simp only [core.option.Option.is_some, Option.isSome_some, true_iff]
        have he1_lt : e1 < script.val.length := by
          by_contra hge
          have hnx : first.next.val = e1 := by rw [hnext1, ite_eq_right hge]
          have he1_eq : e1 = script.val.length := Nat.le_antisymm hline1.2.2.2.1 (Nat.le_of_not_lt hge)
          exact Nat.not_lt_of_ge (he1_eq ▸ hnx ▸ hline2.2.1.1) hline2.1
        have hnx : first.next.val = e1 + 1 := by rw [hnext1, ite_eq_left he1_lt]
        have hline2_0 : IsLine script.val s2 e2 :=
          IsLineFrom.of_tail hline1.2.2 he1_lt (by rw [← hnx]; exact hline2) |>
            IsLineFrom.mono (Nat.zero_le _) hline1.2.1
        have hs1_lt_s2 : s1 < s2 := by
          have h1 : s1 ≤ e1 := hline1.2.2.1
          have h2 : e1 + 1 ≤ s2 := by rw [← hnx]; exact hline2.2.1.1
          exact Nat.lt_of_le_of_lt h1 (Nat.lt_of_lt_of_le (Nat.lt_succ_self e1) h2)
        exact Or.inr ⟨s1, e1, s2, e2, hline1, ⟨first.start.val, first.end.val, htr1⟩,
          hline2_0, ⟨second.start.val, second.end.val, htr2⟩, hs1_lt_s2⟩
      | none =>
        simp only [core.option.Option.is_some, Option.isSome_none, Bool.false_eq_true, false_iff]
        rintro (⟨s, e, ds, de, hline, htr, hds_lt⟩ | ⟨sa, ea, sb, eb, hlinea, htra, hlineb, htrb, hsa_lt⟩)
        · by_cases hlt_s1 : s < s1
          · exact hmin1 s e hline hlt_s1 ⟨ds, de, htr⟩
          · by_cases heq_s1 : s = s1
            · subst heq_s1
              have he_eq : e = e1 := IsLineEnd.unique hline.2.2 hline1.2.2
              subst he_eq
              have ⟨hds, hde⟩ := IsTranslateLine.unique htr htr1
              rw [hds, hde] at hds_lt
              exact hle (by scalar_tac)
            · have hs1_lt : s1 < s := Nat.lt_of_le_of_ne (Nat.le_of_not_lt hlt_s1) (Ne.symm heq_s1)
              have hs_from_s1 : IsLineFrom script.val s1 s e := by
                rcases hline.2.1.2 with rfl | hnl
                · exact False.elim (Nat.not_lt_zero _ hs1_lt)
                · exact ⟨hline.1, ⟨Nat.le_of_lt hs1_lt, Or.inr hnl⟩, hline.2.2⟩
              have ⟨he1_lt, htail⟩ := IsLineFrom.tail_of_gt hline1.2.2 hs_from_s1 hs1_lt
              have hnx : first.next.val = e1 + 1 := by rw [hnext1, ite_eq_left he1_lt]
              exact ho2 s e (by rw [hnx]; exact htail) ⟨ds, de, htr⟩
        · have hs1_le_sa : s1 ≤ sa := by
            by_contra hlt
            exact hmin1 sa ea hlinea (Nat.lt_of_not_ge hlt) htra
          have hs1_lt_sb : s1 < sb := Nat.lt_of_le_of_lt hs1_le_sa hsa_lt
          have hsb_from_s1 : IsLineFrom script.val s1 sb eb := by
            rcases hlineb.2.1.2 with rfl | hnl
            · exact False.elim (Nat.not_lt_zero _ hs1_lt_sb)
            · exact ⟨hlineb.1, ⟨Nat.le_of_lt hs1_lt_sb, Or.inr hnl⟩, hlineb.2.2⟩
          have ⟨he1_lt, htail⟩ := IsLineFrom.tail_of_gt hline1.2.2 hsb_from_s1 hs1_lt_sb
          have hnx : first.next.val = e1 + 1 := by rw [hnext1, ite_eq_left he1_lt]
          exact ho2 sb eb (by rw [hnx]; exact htail) htrb

/-! #### 2. `TargetRule::any` の同値証明 -/

private theorem target_rs_val : gate.target_rule.RS.val = RsBytes := by
  simp [gate.target_rule.RS, RsBytes]

private theorem target_qnt_val : gate.target_rule.QNT.val = QntBytes := by
  simp [gate.target_rule.QNT, QntBytes]

private theorem target_lean_proofs_val : gate.target_rule.LEAN_PROOFS.val = LeanProofsBytes := by
  simp [gate.target_rule.LEAN_PROOFS, LeanProofsBytes]

private theorem target_crates_val : gate.target_rule.CRATES.val = CratesBytes := by
  simp [gate.target_rule.CRATES, CratesBytes]

private theorem target_src_val : gate.target_rule.SRC.val = SrcBytes := by
  simp [gate.target_rule.SRC, SrcBytes]

private theorem slice_len_eq {s : Slice Std.U8} {l : List Std.U8} (h : s.val = l) :
    (Slice.len s).val = l.length := by
  unfold Slice.len
  exact congrArg List.length h

/-- 行 `changed[s..e]` が `verification/lean/` で始まる。 -/
def ProofsPrefix (changed : List Std.U8) (s e : Nat) : Prop :=
  HoldsAt changed s LeanProofsBytes ∧ s + LeanProofsBytes.length ≤ e

/-- 行 `changed[s..e]` が、`verify_lean` で変換している crate ディレクトリ `<dir>/` で始まる。
旧 `grep -E` 規則とは異なり、変換対象ディレクトリは正規表現ではなくリテラルの接頭辞として比較する
（`docs/tooling.md` 記載の仕様差）。 -/
def UnderTranslatedCrate (changed : List Std.U8) (s e : Nat) (verify_lean : List Std.U8) : Prop :=
  ∃ ts te ds de,
    IsLine verify_lean ts te ∧
    IsTranslateLine verify_lean ts te ds de ∧
    HoldsRangeAt changed s verify_lean ds de ∧
    s ≤ e ∧ e ≤ changed.length ∧
    de - ds < e - s ∧
    ∃ h : s + (de - ds) < changed.length, changed[s + (de - ds)] = 47#u8

/-- 行 `changed[s..e]` が `^crates/[^/]+/src/.*\.rs$` に合う。 -/
def IsProductionRust (changed : List Std.U8) (s e : Nat) : Prop :=
  s ≤ e ∧ e ≤ changed.length ∧
  HoldsAt changed s CratesBytes ∧
  ∃ nameEnd,
    s + CratesBytes.length < nameEnd ∧
    nameEnd < e ∧
    (∀ j (hj : j < changed.length), s + CratesBytes.length ≤ j → j < nameEnd → changed[j] ≠ 47#u8) ∧
    HoldsAt changed nameEnd SrcBytes ∧
    nameEnd + SrcBytes.length + RsBytes.length ≤ e ∧
    HoldsAt changed (e - RsBytes.length) RsBytes

/-- 1 行 `changed[s..e]` が `TargetRule` の規則に合う。 -/
def MatchesRule (rule : TargetRule) (changed : List Std.U8) (s e : Nat) (verify_lean : List Std.U8) : Prop :=
  match rule with
  | .RustOrQuint => LineEndsWith changed s e RsBytes ∨ LineEndsWith changed s e QntBytes
  | .Qnt => LineEndsWith changed s e QntBytes
  | .VerifiedByLean => ProofsPrefix changed s e ∨ UnderTranslatedCrate changed s e verify_lean
  | .ProductionRust => IsProductionRust changed s e

/-- 変更ファイル一覧 `changed` のいずれかの行が `TargetRule` の規則に合う。 -/
def AnyTargetMatches (rule : TargetRule) (changed verify_lean : List Std.U8) : Prop :=
  ∃ s e, IsLine changed s e ∧ MatchesRule rule changed s e verify_lean

theorem proofs_prefix_exact_spec (changed : Slice Std.U8) (start «end» : Std.Usize) :
    gate.target_rule.proofs_prefix changed start «end» ⦃ b =>
      b = true ↔ ProofsPrefix changed.val start.val «end».val ⦄ := by
  unfold gate.target_rule.proofs_prefix ProofsPrefix
  apply WP.spec_bind (holds_at_exact_spec changed start gate.target_rule.LEAN_PROOFS)
  intro b hb
  rw [target_lean_proofs_val] at hb
  dsimp only
  split
  · rename_i hbtrue
    have hholds := hb.mp hbtrue
    have hfit : start.val + LeanProofsBytes.length ≤ changed.length :=
      Nat.sub_zero LeanProofsBytes.length ▸ hholds.2.2.1
    have hlen_eq : (Slice.len gate.target_rule.LEAN_PROOFS).val = LeanProofsBytes.length :=
      slice_len_eq target_lean_proofs_val
    step as ⟨ i1, hi1 ⟩
    constructor
    · intro hle
      exact ⟨hholds, by scalar_tac⟩
    · intro ⟨_, hle⟩
      scalar_tac
  · rename_i hbfalse
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro ⟨hholds, _⟩
    exact hbfalse (hb.mpr hholds)

theorem production_rust_exact_spec (changed : Slice Std.U8) (start «end» : Std.Usize) :
    gate.target_rule.production_rust changed start «end» ⦃ b =>
      b = true ↔ IsProductionRust changed.val start.val «end».val ⦄ := by
  unfold gate.target_rule.production_rust IsProductionRust
  dsimp only
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; exact absurd h.1 (by scalar_tac)
  · split
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro h; exact absurd h.2.1 (by scalar_tac)
    · apply WP.spec_bind (holds_at_exact_spec changed start gate.target_rule.CRATES)
      intro b hb
      rw [target_crates_val] at hb
      split
      · rename_i hbtrue
        have hcrates := hb.mp hbtrue
        have hcrates_len : (Slice.len gate.target_rule.CRATES).val = CratesBytes.length :=
          slice_len_eq target_crates_val
        have hcrates_fit : start.val + CratesBytes.length ≤ changed.length :=
          Nat.sub_zero CratesBytes.length ▸ hcrates.2.2.1
        step as ⟨ name_start, hns ⟩
        apply WP.spec_bind (find_byte_exact_spec changed name_start «end» 47#u8)
        intro name_end hne
        split
        · rename_i heq_ns
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          rintro ⟨_, _, _, ne', hne'_gt, hne'_lt, hno_slash, hsrc, _, _⟩
          have hslash : changed.val[ne']'(by scalar_tac) = 47#u8 := by
            have := hsrc.2.2.2 0 (by scalar_tac) (by decide) (by decide)
            simpa [SrcBytes] using this
          have hne_lt : name_end.val < «end».val := by scalar_tac
          obtain ⟨hlt_len, hne_slash⟩ := hne.2.2.2.2.1 hne_lt
          exact hno_slash name_end.val hlt_len (by scalar_tac) (by scalar_tac) hne_slash
        · split
          · rename_i hne_ne hne_ge
            simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            rintro ⟨_, _, _, ne', hne'_gt, hne'_lt, _, hsrc, _, _⟩
            have hne_eq : name_end.val = «end».val := Nat.le_antisymm hne.1 (by scalar_tac)
            have hslash : changed.val[ne']'(by scalar_tac) = 47#u8 := by
              have := hsrc.2.2.2 0 (by scalar_tac) (by decide) (by decide)
              simpa [SrcBytes] using this
            exact hne.2.2.2.2.2 hne_eq ne' (by scalar_tac) (by scalar_tac) hne'_lt hslash
          · rename_i hne_ne hne_lt_not
            have hne_lt : name_end.val < «end».val := by scalar_tac
            have hns_le_end : name_start.val ≤ «end».val := by
              by_contra hgt
              have := hne.2.2.1 (Nat.lt_of_not_ge hgt)
              exact absurd this (by scalar_tac)
            have hns_lt_ne : name_start.val < name_end.val := by
              have := hne.2.1 hns_le_end
              have : name_end.val ≠ name_start.val := fun h => hne_ne (UScalar.eq_of_val_eq h)
              scalar_tac
            apply WP.spec_bind (holds_at_exact_spec changed name_end gate.target_rule.SRC)
            intro b1 hb1
            rw [target_src_val] at hb1
            split
            · rename_i hb1true
              have hsrc := hb1.mp hb1true
              have hsrc_len : (Slice.len gate.target_rule.SRC).val = SrcBytes.length :=
                slice_len_eq target_src_val
              have hsrc_fit : name_end.val + SrcBytes.length ≤ changed.length :=
                Nat.sub_zero SrcBytes.length ▸ hsrc.2.2.1
              step as ⟨ rest, hrest ⟩
              split
              · rename_i hrest_le
                step as ⟨ i3, hi3 ⟩
                have hrs_len : (Slice.len gate.target_rule.RS).val = RsBytes.length :=
                  slice_len_eq target_rs_val
                split
                · rename_i hi3_ge
                  step as ⟨ i6, hi6 ⟩
                  apply WP.spec_mono (holds_at_exact_spec changed i6 gate.target_rule.RS)
                  intro b2 hb2
                  rw [target_rs_val] at hb2
                  rw [hb2]
                  have hi6_eq : i6.val = «end».val - RsBytes.length := by scalar_tac
                  rw [hi6_eq]
                  constructor
                  · intro hrs
                    exact ⟨by scalar_tac, by scalar_tac, hcrates, name_end.val, by scalar_tac, hne_lt,
                      fun j hj h1 h2 => hne.2.2.2.1 j hj (by scalar_tac) h2,
                      hsrc, by scalar_tac, hrs⟩
                  · rintro ⟨_, _, _, _, _, _, _, _, _, hrs⟩
                    exact hrs
                · rename_i hi3_lt
                  simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                  rintro ⟨_, _, _, ne', hne'_gt, hne'_lt, hno_slash, hsrc', hlen', _⟩
                  have hne'_is_first : IsFirstByte changed.val name_start.val «end».val 47#u8 ne' := by
                    have hslash : changed.val[ne']'(by scalar_tac) = 47#u8 := by
                      have := hsrc'.2.2.2 0 (by scalar_tac) (by decide) (by decide)
                      simpa [SrcBytes] using this
                    refine ⟨Nat.le_of_lt hne'_lt, fun _ => by scalar_tac,
                      fun hgt => False.elim (by scalar_tac),
                      fun j hj h1 h2 => hno_slash j hj (by scalar_tac) h2,
                      fun _ => ⟨by scalar_tac, hslash⟩,
                      fun heq => False.elim (Nat.ne_of_lt hne'_lt heq)⟩
                  have heq_ne : name_end.val = ne' := IsFirstByte.unique hne hne'_is_first
                  exact hi3_lt (by scalar_tac)
              · rename_i hrest_gt
                simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                rintro ⟨_, _, _, ne', hne'_gt, hne'_lt, hno_slash, hsrc', hlen', _⟩
                have hne'_is_first : IsFirstByte changed.val name_start.val «end».val 47#u8 ne' := by
                  have hslash : changed.val[ne']'(by scalar_tac) = 47#u8 := by
                    have := hsrc'.2.2.2 0 (by scalar_tac) (by decide) (by decide)
                    simpa [SrcBytes] using this
                  refine ⟨Nat.le_of_lt hne'_lt, fun _ => by scalar_tac,
                    fun hgt => False.elim (by scalar_tac),
                    fun j hj h1 h2 => hno_slash j hj (by scalar_tac) h2,
                    fun _ => ⟨by scalar_tac, hslash⟩,
                    fun heq => False.elim (Nat.ne_of_lt hne'_lt heq)⟩
                have heq_ne : name_end.val = ne' := IsFirstByte.unique hne hne'_is_first
                exact hrest_gt (by scalar_tac)
            · rename_i hb1false
              simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              rintro ⟨_, _, _, ne', hne'_gt, hne'_lt, hno_slash, hsrc', _, _⟩
              have hne'_is_first : IsFirstByte changed.val name_start.val «end».val 47#u8 ne' := by
                have hslash : changed.val[ne']'(by scalar_tac) = 47#u8 := by
                  have := hsrc'.2.2.2 0 (by scalar_tac) (by decide) (by decide)
                  simpa [SrcBytes] using this
                refine ⟨Nat.le_of_lt hne'_lt, fun _ => by scalar_tac,
                  fun hgt => False.elim (by scalar_tac),
                  fun j hj h1 h2 => hno_slash j hj (by scalar_tac) h2,
                  fun _ => ⟨by scalar_tac, hslash⟩,
                  fun heq => False.elim (Nat.ne_of_lt hne'_lt heq)⟩
              have heq_ne : name_end.val = ne' := IsFirstByte.unique hne hne'_is_first
              rw [← heq_ne] at hsrc'
              exact hb1false (hb1.mpr hsrc')
      · rename_i hbfalse
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro ⟨_, _, hcrates, _⟩
        exact hbfalse (hb.mpr hcrates)

/-- `under_translated_crate` の 1 件の `TranslateDir` が一致する条件。 -/
private def MatchesDir (changed : List Std.U8) (s e : Nat) (verify_lean : List Std.U8) (ds de : Nat) : Prop :=
  HoldsRangeAt changed s verify_lean ds de ∧
  s ≤ e ∧ e ≤ changed.length ∧
  de - ds < e - s ∧
  ∃ h : s + (de - ds) < changed.length, changed[s + (de - ds)] = 47#u8

theorem under_translated_crate_loop_exact_spec (changed : Slice Std.U8) (start «end» : Std.Usize)
    (verify_lean : Slice Std.U8) («from» : Std.Usize)
    (hstart : «from».val < verify_lean.length → IsLineStartFrom verify_lean.val 0 «from».val)
    (hpre : ∀ ts te ds de, IsLine verify_lean.val ts te → ts < «from».val →
      IsTranslateLine verify_lean.val ts te ds de → ¬ MatchesDir changed.val start.val «end».val verify_lean.val ds de) :
    gate.target_rule.under_translated_crate_loop changed start «end» verify_lean «from» ⦃ b =>
      b = true ↔ UnderTranslatedCrate changed.val start.val «end».val verify_lean.val ⦄ := by
  unfold gate.target_rule.under_translated_crate_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => verify_lean.length - i.val)
    (fun (i : Std.Usize) =>
      (i.val < verify_lean.length → IsLineStartFrom verify_lean.val 0 i.val) ∧
      ∀ ts te ds de, IsLine verify_lean.val ts te → ts < i.val →
        IsTranslateLine verify_lean.val ts te ds de →
          ¬ MatchesDir changed.val start.val «end».val verify_lean.val ds de)
  · rintro i ⟨histart, hipre⟩
    unfold gate.target_rule.under_translated_crate_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < verify_lean.length := by scalar_tac
      have hisf : IsLineStartFrom verify_lean.val 0 i.val := histart hilt
      apply WP.spec_bind (TranslateDir.find_equiv_spec verify_lean i)
      intro o ho
      cases o with
      | none =>
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨ts, te, ds, de, hline, htr, hholds, hse, helen, hdiff, hslash⟩
        by_cases hts_lt : ts < i.val
        · exact hipre ts te ds de hline hts_lt htr ⟨hholds, hse, helen, hdiff, hslash⟩
        · have hi_le_ts : i.val ≤ ts := Nat.le_of_not_lt hts_lt
          have hline_from_i : IsLineFrom verify_lean.val i.val ts te := by
            rcases hline.2.1.2 with rfl | hnl
            · have hi0 : i.val = 0 := Nat.eq_zero_of_le_zero hi_le_ts
              exact ⟨hline.1, ⟨hi_le_ts, Or.inl hi0.symm⟩, hline.2.2⟩
            · exact ⟨hline.1, ⟨hi_le_ts, Or.inr hnl⟩, hline.2.2⟩
          exact ho ts te hline_from_i ⟨ds, de, htr⟩
      | some dir =>
        obtain ⟨ts, te, hline_i, htr, hnext, hmin⟩ := ho
        have hline_0 : IsLine verify_lean.val ts te := IsLineFrom.mono (Nat.zero_le _) hisf hline_i
        have hstep_inv : ∀ (hnot : ¬ MatchesDir changed.val start.val «end».val verify_lean.val dir.start.val dir.end.val),
            (dir.next.val < verify_lean.length → IsLineStartFrom verify_lean.val 0 dir.next.val) ∧
            (∀ ts' te' ds' de', IsLine verify_lean.val ts' te' → ts' < dir.next.val →
              IsTranslateLine verify_lean.val ts' te' ds' de' →
                ¬ MatchesDir changed.val start.val «end».val verify_lean.val ds' de') ∧
            verify_lean.length - dir.next.val < verify_lean.length - i.val := by
          intro hnot
          have hits : i.val ≤ ts := hline_i.2.1.1
          have htse : ts ≤ te := hline_i.2.2.1
          by_cases htelt : te < verify_lean.length
          · have hnx : dir.next.val = te + 1 := by rw [hnext, ite_eq_left htelt]
            refine ⟨?_, ?_, ?_⟩
            · intro _
              refine ⟨Nat.zero_le _, Or.inr ?_⟩
              rw [hnx]
              exact ⟨htelt, Nat.succ_pos _, hline_i.2.2.2.2.2 htelt⟩
            · intro ts' te' ds' de' hline' hts'_lt htr'
              by_cases hlt_i : ts' < i.val
              · exact hipre ts' te' ds' de' hline' hlt_i htr'
              · have hi_le : i.val ≤ ts' := Nat.le_of_not_lt hlt_i
                have hline'_i : IsLineFrom verify_lean.val i.val ts' te' := by
                  rcases hline'.2.1.2 with rfl | hnl
                  · exact ⟨hline'.1, ⟨hi_le, Or.inl (Nat.eq_zero_of_le_zero hi_le).symm⟩, hline'.2.2⟩
                  · exact ⟨hline'.1, ⟨hi_le, Or.inr hnl⟩, hline'.2.2⟩
                by_cases hlt_ts : ts' < ts
                · exact False.elim (hmin ts' te' hline'_i hlt_ts ⟨ds', de', htr'⟩)
                · by_cases heq_ts : ts' = ts
                  · subst heq_ts
                    have heq_te : te' = te := IsLineEnd.unique hline'.2.2 hline_i.2.2
                    subst heq_te
                    have ⟨hds, hde⟩ := IsTranslateLine.unique htr' htr
                    rw [hds, hde]
                    exact hnot
                  · have hts_lt : ts < ts' := Nat.lt_of_le_of_ne (Nat.le_of_not_lt hlt_ts) (Ne.symm heq_ts)
                    have hline'_ts : IsLineFrom verify_lean.val ts ts' te' := by
                      rcases hline'.2.1.2 with rfl | hnl
                      · exact False.elim (Nat.not_lt_zero _ hts_lt)
                      · exact ⟨hline'.1, ⟨Nat.le_of_lt hts_lt, Or.inr hnl⟩, hline'.2.2⟩
                    have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hline_i.2.2 hline'_ts hts_lt
                    exact False.elim (Nat.not_lt_of_ge htail.2.1.1 (hnx ▸ hts'_lt))
            · exact Nat.sub_lt_sub_left hilt
                (Nat.lt_of_le_of_lt (Nat.le_trans hits htse) (hnx ▸ Nat.lt_succ_self te))
          · have hnx : dir.next.val = te := by rw [hnext, ite_eq_right htelt]
            have hte_eq : te = verify_lean.length := Nat.le_antisymm hline_i.2.2.2.1 (Nat.le_of_not_lt htelt)
            refine ⟨?_, ?_, ?_⟩
            · intro hnx_lt
              have hbad : verify_lean.length < verify_lean.length := by
                rw [hnx, hte_eq] at hnx_lt
                exact hnx_lt
              exact False.elim (Nat.lt_irrefl _ hbad)
            · intro ts' te' ds' de' hline' hts'_lt htr'
              by_cases hlt_i : ts' < i.val
              · exact hipre ts' te' ds' de' hline' hlt_i htr'
              · have hi_le : i.val ≤ ts' := Nat.le_of_not_lt hlt_i
                have hline'_i : IsLineFrom verify_lean.val i.val ts' te' := by
                  rcases hline'.2.1.2 with rfl | hnl
                  · exact ⟨hline'.1, ⟨hi_le, Or.inl (Nat.eq_zero_of_le_zero hi_le).symm⟩, hline'.2.2⟩
                  · exact ⟨hline'.1, ⟨hi_le, Or.inr hnl⟩, hline'.2.2⟩
                by_cases hlt_ts : ts' < ts
                · exact False.elim (hmin ts' te' hline'_i hlt_ts ⟨ds', de', htr'⟩)
                · by_cases heq_ts : ts' = ts
                  · subst heq_ts
                    have heq_te : te' = te := IsLineEnd.unique hline'.2.2 hline_i.2.2
                    subst heq_te
                    have ⟨hds, hde⟩ := IsTranslateLine.unique htr' htr
                    rw [hds, hde]
                    exact hnot
                  · have hts_lt : ts < ts' := Nat.lt_of_le_of_ne (Nat.le_of_not_lt hlt_ts) (Ne.symm heq_ts)
                    have hline'_ts : IsLineFrom verify_lean.val ts ts' te' := by
                      rcases hline'.2.1.2 with rfl | hnl
                      · exact False.elim (Nat.not_lt_zero _ hts_lt)
                      · exact ⟨hline'.1, ⟨Nat.le_of_lt hts_lt, Or.inr hnl⟩, hline'.2.2⟩
                    have ⟨htelt', _⟩ := IsLineFrom.tail_of_gt hline_i.2.2 hline'_ts hts_lt
                    exact False.elim (htelt htelt')
            · exact Nat.sub_lt_sub_left hilt (hnx ▸ hte_eq ▸ hilt)
        apply WP.spec_bind (holds_range_at_exact_spec changed start verify_lean dir.start dir.end)
        intro b hb
        split
        · rename_i hbtrue
          have hholds := hb.mp hbtrue
          split
          · rename_i hse
            split
            · rename_i helen
              have hds_le_de : dir.start.val ≤ dir.end.val := hholds.1
              step as ⟨ i2, hi2 ⟩
              step as ⟨ i3, hi3 ⟩
              split
              · rename_i hi2_lt
                step as ⟨ i4, hi4 ⟩
                step as ⟨ i5, hi5 ⟩
                split
                · rename_i hslash
                  simp only [WP.spec_ok, true_iff]
                  refine ⟨ts, te, dir.start.val, dir.end.val, hline_0, htr, hholds,
                    by scalar_tac, by scalar_tac, by scalar_tac, by scalar_tac, ?_⟩
                  have hi5' : i5 = changed.val[start.val + (dir.end.val - dir.start.val)]'(by scalar_tac) := by
                    simpa [hi4, hi2] using hi5
                  rw [← hi5']
                  exact hslash
                · rename_i hnslash
                  simp only [WP.spec_ok]
                  apply hstep_inv
                  intro ⟨_, _, _, _, hlen', hslash'⟩
                  have hi5' : i5 = changed.val[start.val + (dir.end.val - dir.start.val)]'(by scalar_tac) := by
                    simpa [hi4, hi2] using hi5
                  exact hnslash (hi5'.trans hslash')
              · rename_i hi2_ge
                simp only [WP.spec_ok]
                apply hstep_inv
                intro ⟨_, _, _, hdiff, _⟩
                exact hi2_ge (by scalar_tac)
            · rename_i helen_gt
              simp only [WP.spec_ok]
              have ⟨h1, h2, h3⟩ := hstep_inv (fun ⟨_, _, helen', _, _⟩ => helen_gt (by scalar_tac))
              exact ⟨⟨h1, h2⟩, h3⟩
          · rename_i hse_gt
            simp only [WP.spec_ok]
            have ⟨h1, h2, h3⟩ := hstep_inv (fun ⟨_, hse', _, _, _⟩ => hse_gt (by scalar_tac))
            exact ⟨⟨h1, h2⟩, h3⟩
        · rename_i hbfalse
          simp only [WP.spec_ok]
          have ⟨h1, h2, h3⟩ := hstep_inv (fun ⟨hholds, _, _, _, _⟩ => hbfalse (hb.mpr hholds))
          exact ⟨⟨h1, h2⟩, h3⟩
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨ts, te, ds, de, hline, htr, hholds, hse, helen, hdiff, hslash⟩
      exact hipre ts te ds de hline (Nat.lt_of_lt_of_le hline.1 (by scalar_tac)) htr
        ⟨hholds, hse, helen, hdiff, hslash⟩
  · exact ⟨hstart, hpre⟩

theorem under_translated_crate_exact_spec (changed : Slice Std.U8) (start «end» : Std.Usize)
    (verify_lean : Slice Std.U8) :
    gate.target_rule.under_translated_crate changed start «end» verify_lean ⦃ b =>
      b = true ↔ UnderTranslatedCrate changed.val start.val «end».val verify_lean.val ⦄ :=
  under_translated_crate_loop_exact_spec changed start «end» verify_lean 0#usize
    (fun _ => ⟨Nat.le_refl _, Or.inl rfl⟩)
    (fun _ _ _ _ _ hlt _ _ => False.elim (Nat.not_lt_zero _ hlt))

theorem TargetRule.matches_exact_spec (rule : TargetRule) (changed : Slice Std.U8) (start «end» : Std.Usize)
    (verify_lean : Slice Std.U8) :
    TargetRule.matches rule changed start «end» verify_lean ⦃ b =>
      b = true ↔ MatchesRule rule changed.val start.val «end».val verify_lean.val ⦄ := by
  unfold TargetRule.matches MatchesRule
  cases rule with
  | RustOrQuint =>
    apply WP.spec_bind (line_ends_with_exact_spec changed start «end» gate.target_rule.RS)
    intro b1 hb1
    rw [target_rs_val] at hb1
    dsimp only
    split
    · rename_i hb1t
      simp only [WP.spec_ok, true_iff]
      exact Or.inl (hb1.mp hb1t)
    · rename_i hb1f
      apply WP.spec_mono (line_ends_with_exact_spec changed start «end» gate.target_rule.QNT)
      intro b2 hb2
      rw [target_qnt_val] at hb2
      rw [hb2]
      constructor
      · exact Or.inr
      · rintro (hrs | hqnt)
        · exact False.elim (hb1f (hb1.mpr hrs))
        · exact hqnt
  | Qnt =>
    apply WP.spec_mono (line_ends_with_exact_spec changed start «end» gate.target_rule.QNT)
    intro b hb
    rw [target_qnt_val] at hb
    exact hb
  | VerifiedByLean =>
    apply WP.spec_bind (proofs_prefix_exact_spec changed start «end»)
    intro b1 hb1
    dsimp only
    split
    · rename_i hb1t
      simp only [WP.spec_ok, true_iff]
      exact Or.inl (hb1.mp hb1t)
    · rename_i hb1f
      apply WP.spec_mono (under_translated_crate_exact_spec changed start «end» verify_lean)
      intro b2 hb2
      rw [hb2]
      constructor
      · exact Or.inr
      · rintro (hp | hu)
        · exact False.elim (hb1f (hb1.mpr hp))
        · exact hu
  | ProductionRust =>
    exact production_rust_exact_spec changed start «end»

theorem any_loop_exact_spec (rule : TargetRule) (changed verify_lean : Slice Std.U8) (start : Std.Usize)
    (hstart : start.val < changed.length → IsLineStartFrom changed.val 0 start.val)
    (hpre : ∀ s e, IsLine changed.val s e → s < start.val →
      ¬ MatchesRule rule changed.val s e verify_lean.val) :
    TargetRule.any_loop rule changed verify_lean start ⦃ b =>
      b = true ↔ AnyTargetMatches rule changed.val verify_lean.val ⦄ := by
  unfold TargetRule.any_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val)
    (fun (i : Std.Usize) =>
      (i.val < changed.length → IsLineStartFrom changed.val 0 i.val) ∧
      ∀ s e, IsLine changed.val s e → s < i.val →
        ¬ MatchesRule rule changed.val s e verify_lean.val)
  · rintro i ⟨histart, hipre⟩
    unfold TargetRule.any_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < changed.length := by scalar_tac
      have hile : i.val ≤ changed.length := Nat.le_of_lt hilt
      have hisf : IsLineStartFrom changed.val 0 i.val := histart hilt
      apply WP.spec_bind (line_end_exact_spec changed i hile)
      intro «end» hend
      have hline_i : IsLine changed.val i.val «end».val := ⟨hilt, hisf, hend⟩
      apply WP.spec_bind (TargetRule.matches_exact_spec rule changed i «end» verify_lean)
      intro b hb
      split
      · rename_i hbt
        simp only [WP.spec_ok, true_iff]
        exact ⟨i.val, «end».val, hline_i, hb.mp hbt⟩
      · rename_i hbf
        have hnot_i : ¬ MatchesRule rule changed.val i.val «end».val verify_lean.val :=
          fun hm => hbf (hb.mpr hm)
        split
        · rename_i hend_ge
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          rintro ⟨s, e, hline, hmatch⟩
          by_cases hlt_i : s < i.val
          · exact hipre s e hline hlt_i hmatch
          · have hi_le : i.val ≤ s := Nat.le_of_not_lt hlt_i
            have hline_from_i : IsLineFrom changed.val i.val s e := by
              rcases hline.2.1.2 with rfl | hnl
              · exact ⟨hline.1, ⟨hi_le, Or.inl (Nat.eq_zero_of_le_zero hi_le).symm⟩, hline.2.2⟩
              · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
            have ⟨hseq, heeq⟩ := IsLineFrom.not_gt_of_end_ge hend (by scalar_tac) hline_from_i
            subst hseq; subst heeq
            exact hnot_i hmatch
        · rename_i hend_lt_not
          have hend_lt : «end».val < changed.length := by scalar_tac
          step as ⟨ i1, hi1 ⟩
          refine ⟨?_, ?_, ?_⟩
          · intro _
            refine ⟨Nat.zero_le _, Or.inr ?_⟩
            rw [hi1]
            exact ⟨hend_lt, Nat.succ_pos _, hend.2.2.2 hend_lt⟩
          · intro s e hline hs_lt
            by_cases hlt_i : s < i.val
            · exact hipre s e hline hlt_i
            · have hi_le : i.val ≤ s := Nat.le_of_not_lt hlt_i
              by_cases heq_i : s = i.val
              · subst heq_i
                have heq_e : e = «end».val := IsLineEnd.unique hline.2.2 hend
                subst heq_e
                exact hnot_i
              · have hi_lt : i.val < s := Nat.lt_of_le_of_ne hi_le (Ne.symm heq_i)
                have hline_from_i : IsLineFrom changed.val i.val s e := by
                  rcases hline.2.1.2 with rfl | hnl
                  · exact False.elim (Nat.not_lt_zero _ hi_lt)
                  · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
                have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hend hline_from_i hi_lt
                exact False.elim (Nat.not_lt_of_ge htail.2.1.1 (hi1 ▸ hs_lt))
          · exact Nat.sub_lt_sub_left hilt
              (Nat.lt_of_le_of_lt hend.1 (hi1 ▸ Nat.lt_succ_self _))
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨s, e, hline, hmatch⟩
      exact hipre s e hline (Nat.lt_of_lt_of_le hline.1 (by scalar_tac)) hmatch
  · exact ⟨hstart, hpre⟩

/-- `TargetRule::any` は、変更ファイル一覧 `changed` と `verify-lean.sh` の内容について、
`AnyTargetMatches`（`grep -E` の 4 式に対応する規則述語。ただし `VerifiedByLean` の変換対象ディレクトリは
旧 `grep -E` とは異なり正規表現ではなくリテラルの接頭辞として比較する、`docs/tooling.md` 記載の仕様差）
と同値な真偽値を返す。 -/
theorem TargetRule.any_spec (rule : TargetRule) (changed verify_lean : Slice Std.U8) :
    TargetRule.any rule changed verify_lean ⦃ b =>
      b = true ↔ AnyTargetMatches rule changed.val verify_lean.val ⦄ :=
  any_loop_exact_spec rule changed verify_lean 0#usize
    (fun _ => ⟨Nat.le_refl _, Or.inl rfl⟩)
    (fun _ _ _ hlt => False.elim (Nat.not_lt_zero _ hlt))

/-! #### 3. `failure_points_at_change` の同値証明 -/

private theorem fp_rs_val : gate.failure_points.RS.val = RsBytes := by
  simp [gate.failure_points.RS, RsBytes]

private theorem fp_qnt_val : gate.failure_points.QNT.val = QntBytes := by
  simp [gate.failure_points.QNT, QntBytes]

private theorem fp_error_val : gate.failure_points.ERROR.val = ErrorBytes := by
  simp [gate.failure_points.ERROR, ErrorBytes]

private theorem fp_warning_val : gate.failure_points.WARNING.val = WarningBytes := by
  simp [gate.failure_points.WARNING, WarningBytes]

private theorem fp_arrow_val : gate.failure_points.ARROW.val = ArrowBytes := by
  simp [gate.failure_points.ARROW, ArrowBytes]

private theorem fp_panicked_at_val : gate.failure_points.PANICKED_AT.val = PanickedAtBytes := by
  simp [gate.failure_points.PANICKED_AT, PanickedAtBytes]

/-- `[A-Z0-9]`。 -/
def IsUpperOrDigit (b : Std.U8) : Prop :=
  (65 ≤ b.val ∧ b.val ≤ 90) ∨ (48 ≤ b.val ∧ b.val ≤ 57)

/-- `idx` は `log[from_..stop]` の先頭から続く `[A-Z0-9]` の直後の位置。 -/
def IsCodeEnd (log : List Std.U8) (from_ stop idx : Nat) : Prop :=
  from_ ≤ idx ∧ idx ≤ stop ∧
  (∀ j (hj : j < log.length), from_ ≤ j → j < idx → IsUpperOrDigit log[j]) ∧
  (idx < stop → ∀ h : idx < log.length, ¬ IsUpperOrDigit log[idx])

/-- 行 `log[line..lineStop]` が `^error(\[[A-Z0-9]+\])?:` に合う。 -/
def IsErrorHeading (log : List Std.U8) (line lineStop : Nat) : Prop :=
  HoldsAt log line ErrorBytes ∧
  line + ErrorBytes.length < lineStop ∧
  ∃ hlen : line + ErrorBytes.length < log.length,
    log[line + ErrorBytes.length] = 58#u8 ∨
    (log[line + ErrorBytes.length] = 91#u8 ∧
     ∃ idx,
       line + ErrorBytes.length + 1 < idx ∧
       idx + 1 < lineStop ∧
       (∀ j (hj : j < log.length), line + ErrorBytes.length + 1 ≤ j → j < idx → IsUpperOrDigit log[j]) ∧
       ∃ h1 : idx < log.length, ∃ h2 : idx + 1 < log.length,
         log[idx] = 93#u8 ∧ log[idx + 1] = 58#u8)

/-- 行の先頭が `warning` で始まる。 -/
def StartsWithWarning (log : List Std.U8) (line : Nat) : Prop :=
  HoldsAt log line WarningBytes

/-- `pos` は行 `log[line..lineStop]` の先頭空白の直後の位置。 -/
def IsAfterSpaces (log : List Std.U8) (line lineStop pos : Nat) : Prop :=
  line ≤ pos ∧ pos ≤ lineStop ∧
  (∀ j (hj : j < log.length), line ≤ j → j < pos → log[j] = 32#u8) ∧
  (pos < lineStop → ∀ h : pos < log.length, log[pos] ≠ 32#u8)

/-- 行 `log[line..lineStop]` が先頭空白の後に `--> ` を持ち、その直後が `loc`（行内）。 -/
def IsArrowLine (log : List Std.U8) (line lineStop loc : Nat) : Prop :=
  ∃ pos,
    line ≤ pos ∧
    (∀ j (hj : j < log.length), line ≤ j → j < pos → log[j] = 32#u8) ∧
    HoldsAt log pos ArrowBytes ∧
    loc = pos + ArrowBytes.length ∧
    loc ≤ lineStop

/-- 場所 `log[loc..locEnd]` の最初の `:` までが `path[s..e]` と一致する。 -/
def LocationNames (log : List Std.U8) (loc locEnd : Nat) (path : List Std.U8) (s e : Nat) : Prop :=
  ∃ fileEnd,
    IsFirstByte log loc locEnd 58#u8 fileEnd ∧
    s ≤ e ∧ loc ≤ fileEnd ∧
    fileEnd - loc = e - s ∧
    HoldsRangeAt log loc path s e

/-- 行 `log[at_..lineStop]` の中に、`grep -o 'panicked at [^ ]*'` と同じ非重複走査で
`path[s..e]` を指す `panicked at <loc>` がある。 -/
inductive PanicNamesFrom (log : List Std.U8) (lineStop : Nat) (path : List Std.U8) (s e : Nat) : Nat → Prop where
  | hit {at_ loc locEnd : Nat} :
      at_ < lineStop →
      HoldsAt log at_ PanickedAtBytes →
      loc = at_ + PanickedAtBytes.length →
      loc ≤ lineStop →
      IsFirstByte log loc lineStop 32#u8 locEnd →
      LocationNames log loc locEnd path s e →
      PanicNamesFrom log lineStop path s e at_
  | skipMatch {at_ loc locEnd : Nat} :
      at_ < lineStop →
      HoldsAt log at_ PanickedAtBytes →
      loc = at_ + PanickedAtBytes.length →
      loc ≤ lineStop →
      IsFirstByte log loc lineStop 32#u8 locEnd →
      ¬ LocationNames log loc locEnd path s e →
      PanicNamesFrom log lineStop path s e locEnd →
      PanicNamesFrom log lineStop path s e at_
  | step {at_ : Nat} :
      at_ < lineStop →
      ¬ (HoldsAt log at_ PanickedAtBytes ∧ at_ + PanickedAtBytes.length ≤ lineStop) →
      PanicNamesFrom log lineStop path s e (at_ + 1) →
      PanicNamesFrom log lineStop path s e at_

/-- 行 `line` の直前の時点で、`error` 見出しの後に `warning` 行が来ていない状態にある。 -/
def InErrorBefore (log : List Std.U8) (line : Nat) : Prop :=
  ∃ eh ehStop, IsLine log eh ehStop ∧ eh < line ∧ IsErrorHeading log eh ehStop ∧
    ∀ w wStop, IsLine log w wStop → eh < w → w < line → ¬ StartsWithWarning log w

/-- 行 `(line, lineStop)` が、失敗の場所として `path[s..e]` を指している。 -/
def LineNamesFile (log path : List Std.U8) (s e line lineStop : Nat) : Prop :=
  (InErrorBefore log line ∧
    ∃ loc, IsArrowLine log line lineStop loc ∧ LocationNames log loc lineStop path s e) ∨
  PanicNamesFrom log lineStop path s e line

/-- ログ `log` のいずれかの行が、失敗の場所として `path[s..e]` を指している。 -/
def LogNamesFile (log path : List Std.U8) (s e : Nat) : Prop :=
  ∃ line lineStop, IsLine log line lineStop ∧ LineNamesFile log path s e line lineStop

/-- `b` は `text[start..stop]` のベース名の開始位置（最後の `/` の直後、無ければ `start`）。 -/
def IsBaseNameStart (text : List Std.U8) (start stop b : Nat) : Prop :=
  start ≤ b ∧ b ≤ stop ∧
  (∀ j (hj : j < text.length), b ≤ j → j < stop → text[j] ≠ 47#u8) ∧
  (start < b → ∃ h : b - 1 < text.length, text[b - 1] = 47#u8)

/-- `log` のどこかの位置に `text[s..e]` がそのまま現れる。 -/
def LogContains (log text : List Std.U8) (s e : Nat) : Prop :=
  ∃ at_, at_ < log.length ∧ HoldsRangeAt log at_ text s e

/-- 失敗ログ `log` が変更ファイル一覧 `changed` のいずれかを指している（`.rs` なら `error` 後の `-->` か
`panicked at `、`.qnt` ならベース名がログに含まれる）。 -/
def FailurePointsAtChange (log changed : List Std.U8) : Prop :=
  ∃ s e, IsLine changed s e ∧
    ((LineEndsWith changed s e RsBytes ∧ LogNamesFile log changed s e) ∨
     (LineEndsWith changed s e QntBytes ∧
      ∃ b, IsBaseNameStart changed s e b ∧ LogContains log changed b e))

theorem IsCodeEnd.unique_le {log : List Std.U8} {from_ stop i1 i2 : Nat} (hstop : stop ≤ log.length)
    (h1 : IsCodeEnd log from_ stop i1) (h2 : IsCodeEnd log from_ stop i2) : i1 = i2 := by
  by_cases hlt : i1 < i2
  · have hi1_stop : i1 < stop := Nat.lt_of_lt_of_le hlt h2.2.1
    have hi1_len : i1 < log.length := Nat.lt_of_lt_of_le hi1_stop hstop
    exact False.elim (h1.2.2.2 hi1_stop hi1_len (h2.2.2.1 i1 hi1_len h1.1 hlt))
  · by_cases hgt : i2 < i1
    · have hi2_stop : i2 < stop := Nat.lt_of_lt_of_le hgt h1.2.1
      have hi2_len : i2 < log.length := Nat.lt_of_lt_of_le hi2_stop hstop
      exact False.elim (h2.2.2.2 hi2_stop hi2_len (h1.2.2.1 i2 hi2_len h2.1 hgt))
    · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)

theorem IsAfterSpaces.unique {log : List Std.U8} {line lineStop p1 p2 : Nat} (hstop : lineStop ≤ log.length)
    (h1 : IsAfterSpaces log line lineStop p1) (h2 : IsAfterSpaces log line lineStop p2) : p1 = p2 := by
  by_cases hlt : p1 < p2
  · have hp1_stop : p1 < lineStop := Nat.lt_of_lt_of_le hlt h2.2.1
    have hp1_len : p1 < log.length := Nat.lt_of_lt_of_le hp1_stop hstop
    exact False.elim (h1.2.2.2 hp1_stop hp1_len (h2.2.2.1 p1 hp1_len h1.1 hlt))
  · by_cases hgt : p2 < p1
    · have hp2_stop : p2 < lineStop := Nat.lt_of_lt_of_le hgt h1.2.1
      have hp2_len : p2 < log.length := Nat.lt_of_lt_of_le hp2_stop hstop
      exact False.elim (h2.2.2.2 hp2_stop hp2_len (h1.2.2.1 p2 hp2_len h2.1 hgt))
    · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)

theorem IsBaseNameStart.unique {text : List Std.U8} {start stop b1 b2 : Nat}
    (h1 : IsBaseNameStart text start stop b1) (h2 : IsBaseNameStart text start stop b2) : b1 = b2 := by
  by_cases hlt : b1 < b2
  · have hsb2 : start < b2 := Nat.lt_of_le_of_lt h1.1 hlt
    obtain ⟨hprev_len, hslash⟩ := h2.2.2.2 hsb2
    have hb1_le : b1 ≤ b2 - 1 := Nat.le_sub_one_of_lt hlt
    have hb2_pos : 0 < b2 := Nat.lt_of_le_of_lt (Nat.zero_le _) hsb2
    have hprev_lt : b2 - 1 < stop := Nat.lt_of_lt_of_le (Nat.sub_lt hb2_pos Nat.zero_lt_one) h2.2.1
    exact False.elim (h1.2.2.1 (b2 - 1) hprev_len hb1_le hprev_lt hslash)
  · by_cases hgt : b2 < b1
    · have hsb1 : start < b1 := Nat.lt_of_le_of_lt h2.1 hgt
      obtain ⟨hprev_len, hslash⟩ := h1.2.2.2 hsb1
      have hb2_le : b2 ≤ b1 - 1 := Nat.le_sub_one_of_lt hgt
      have hb1_pos : 0 < b1 := Nat.lt_of_le_of_lt (Nat.zero_le _) hsb1
      have hprev_lt : b1 - 1 < stop := Nat.lt_of_lt_of_le (Nat.sub_lt hb1_pos Nat.zero_lt_one) h1.2.1
      exact False.elim (h2.2.2.1 (b1 - 1) hprev_len hb2_le hprev_lt hslash)
    · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)

private theorem holds_at_idx {text pat : List Std.U8} {at_ k : Nat}
    (h : HoldsAt text at_ pat) (hk : k < pat.length) :
    ∃ hlen : at_ + k < text.length, text[at_ + k] = pat[k] := by
  have hfit : at_ + pat.length ≤ text.length := Nat.sub_zero pat.length ▸ h.2.2.1
  have hlen : at_ + k < text.length := Nat.lt_of_lt_of_le (Nat.add_lt_add_left hk at_) hfit
  refine ⟨hlen, ?_⟩
  have heq := h.2.2.2 k hlen (by simpa using hk) (by simpa using hk)
  simpa using heq

private theorem not_error_and_warning {log : List Std.U8} {line lineStop : Nat}
    (he : IsErrorHeading log line lineStop) (hw : StartsWithWarning log line) : False := by
  obtain ⟨_, h0e⟩ := holds_at_idx he.1 (k := 0) (by decide)
  obtain ⟨_, h0w⟩ := holds_at_idx hw (k := 0) (by decide)
  simp only [Nat.add_zero, ErrorBytes, WarningBytes] at h0e h0w
  rw [h0e] at h0w
  exact absurd h0w (by decide)

private theorem not_arrow_and_error {log : List Std.U8} {line lineStop loc : Nat}
    (ha : IsArrowLine log line lineStop loc) (he : IsErrorHeading log line lineStop) : False := by
  obtain ⟨pos, hle, hsp, harrow, _, _⟩ := ha
  obtain ⟨hln, h0e⟩ := holds_at_idx he.1 (k := 0) (by decide)
  simp only [Nat.add_zero, ErrorBytes] at hln h0e
  by_cases hlt : line < pos
  · have hsp0 := hsp line hln (Nat.le_refl _) hlt
    rw [h0e] at hsp0
    exact absurd hsp0 (by decide)
  · have heq : pos = line := Nat.le_antisymm (Nat.le_of_not_lt hlt) hle
    subst heq
    obtain ⟨_, h0a⟩ := holds_at_idx harrow (k := 0) (by decide)
    simp only [Nat.add_zero, ArrowBytes] at h0a
    rw [h0e] at h0a
    exact absurd h0a (by decide)

private theorem not_arrow_and_warning {log : List Std.U8} {line lineStop loc : Nat}
    (ha : IsArrowLine log line lineStop loc) (hw : StartsWithWarning log line) : False := by
  obtain ⟨pos, hle, hsp, harrow, _, _⟩ := ha
  obtain ⟨hln, h0w⟩ := holds_at_idx hw (k := 0) (by decide)
  simp only [Nat.add_zero, WarningBytes] at hln h0w
  by_cases hlt : line < pos
  · have hsp0 := hsp line hln (Nat.le_refl _) hlt
    rw [h0w] at hsp0
    exact absurd hsp0 (by decide)
  · have heq : pos = line := Nat.le_antisymm (Nat.le_of_not_lt hlt) hle
    subst heq
    obtain ⟨_, h0a⟩ := holds_at_idx harrow (k := 0) (by decide)
    simp only [Nat.add_zero, ArrowBytes] at h0a
    rw [h0w] at h0a
    exact absurd h0a (by decide)

private theorem not_rs_and_qnt {text : List Std.U8} {s e : Nat}
    (hrs : LineEndsWith text s e RsBytes) (hqnt : LineEndsWith text s e QntBytes) : False := by
  obtain ⟨h1, hrs_last⟩ := holds_at_idx hrs.2.2 (k := 2) (by decide)
  obtain ⟨h2, hqnt_last⟩ := holds_at_idx hqnt.2.2 (k := 3) (by decide)
  have heq_idx : e - RsBytes.length + 2 = e - QntBytes.length + 3 := by
    have := hrs.2.1
    have := hqnt.2.1
    have : RsBytes.length = 3 := rfl
    have : QntBytes.length = 4 := rfl
    scalar_tac
  have hsame : text[e - RsBytes.length + 2]'h1 = text[e - QntBytes.length + 3]'h2 := by
    congr 1
  rw [hrs_last, hqnt_last] at hsame
  exact absurd hsame (by decide)

theorem upper_or_digit_exact_spec (byte : Std.U8) :
    upper_or_digit byte ⦃ b => b = true ↔ IsUpperOrDigit byte ⦄ := by
  unfold upper_or_digit IsUpperOrDigit
  split_ifs <;>
    simp only [WP.spec_ok, true_iff, false_iff, Bool.false_eq_true] <;>
    scalar_tac

theorem code_end_loop_exact_spec (log : Slice Std.U8) («from» stop index : Std.Usize)
    (hstop : stop.val ≤ log.length) (h1 : «from».val ≤ index.val) (h2 : index.val ≤ stop.val)
    (hpre : ∀ j (hj : j < log.length), «from».val ≤ j → j < index.val → IsUpperOrDigit log.val[j]) :
    code_end_loop log stop index ⦃ r => IsCodeEnd log.val «from».val stop.val r.val ⦄ := by
  unfold code_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => stop.val - i.val)
    (fun (i : Std.Usize) => «from».val ≤ i.val ∧ i.val ≤ stop.val ∧
      ∀ j (hj : j < log.length), «from».val ≤ j → j < i.val → IsUpperOrDigit log.val[j])
  · rintro i ⟨hi1, hi2, hipre⟩
    unfold code_end_loop.body
    dsimp only
    split
    · rename_i hlt_stop
      split
      · rename_i hlt_len
        step as ⟨ b, hb ⟩
        apply WP.spec_bind (upper_or_digit_exact_spec b)
        intro c hc
        split
        · rename_i hct
          step as ⟨ i1, hi1' ⟩
          refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
          intro j hj hfj hji
          by_cases hjlt : j < i.val
          · exact hipre j hj hfj hjlt
          · have hjeq : j = i.val := by scalar_tac
            subst hjeq
            rw [← hb]
            exact hc.mp hct
        · rename_i hcf
          simp only [WP.spec_ok]
          refine ⟨hi1, hi2, hipre, ?_⟩
          intro _ _ hu
          rw [← hb] at hu
          exact hcf (hc.mpr hu)
      · rename_i hge_len
        exact False.elim (by scalar_tac)
    · rename_i hge_stop
      simp only [WP.spec_ok]
      refine ⟨hi1, hi2, hipre, fun hlt => False.elim (by scalar_tac)⟩
  · exact ⟨h1, h2, hpre⟩

theorem code_end_exact_spec (log : Slice Std.U8) («from» stop : Std.Usize)
    (hfs : «from».val ≤ stop.val) (hstop : stop.val ≤ log.length) :
    code_end log «from» stop ⦃ r => IsCodeEnd log.val «from».val stop.val r.val ⦄ :=
  code_end_loop_exact_spec log «from» stop «from» hstop (Nat.le_refl _) hfs
    (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

theorem error_heading_exact_spec (log : Slice Std.U8) (line line_stop : Std.Usize)
    (hstop : line_stop.val ≤ log.length) :
    error_heading log line line_stop ⦃ b =>
      b = true ↔ IsErrorHeading log.val line.val line_stop.val ⦄ := by
  unfold error_heading IsErrorHeading
  apply WP.spec_bind (holds_at_exact_spec log line gate.failure_points.ERROR)
  intro b hb
  rw [fp_error_val] at hb
  split
  · rename_i hbt
    have herr := hb.mp hbt
    have herr_len : (Slice.len gate.failure_points.ERROR).val = ErrorBytes.length :=
      slice_len_eq fp_error_val
    have herr_fit : line.val + ErrorBytes.length ≤ log.length :=
      Nat.sub_zero ErrorBytes.length ▸ herr.2.2.1
    step as ⟨ i1, hi1 ⟩
    split
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro ⟨_, hlt, _⟩
      exact absurd hlt (by scalar_tac)
    · rename_i hlt_not
      step as ⟨ after, hafter ⟩
      step as ⟨ ch, hch ⟩
      have hafter_eq : after.val = line.val + ErrorBytes.length := by scalar_tac
      have hafter_lt_stop : line.val + ErrorBytes.length < line_stop.val := by scalar_tac
      have hafter_lt_len : line.val + ErrorBytes.length < log.length := Nat.lt_of_lt_of_le hafter_lt_stop hstop
      have hch' : ch = log.val[line.val + ErrorBytes.length]'hafter_lt_len := by
        simpa [hafter_eq] using hch
      split
      · rename_i hcolon
        simp only [WP.spec_ok, true_iff]
        exact ⟨herr, hafter_lt_stop, hafter_lt_len, Or.inl (hch'.symm.trans hcolon)⟩
      · rename_i hncolon
        split
        · rename_i hnlbrack
          simp only [bne_iff_ne] at hnlbrack
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          rintro ⟨_, _, _, hc | ⟨hlb, _⟩⟩
          · exact hncolon (hch'.trans hc)
          · exact hnlbrack (hch'.trans hlb)
        · rename_i hlbrack_neg
          simp only [bne_iff_ne, Decidable.not_not] at hlbrack_neg
          step as ⟨ i4, hi4 ⟩
          have hi4_le : i4.val ≤ line_stop.val := by scalar_tac
          apply WP.spec_bind (code_end_exact_spec log i4 line_stop hi4_le hstop)
          intro idx hidx
          have hi4_eq : i4.val = line.val + ErrorBytes.length + 1 := by scalar_tac
          split
          · rename_i hidx_gt
            split
            · rename_i hidx_lt
              step as ⟨ i5, hi5 ⟩
              split
              · rename_i hi5_gt
                step as ⟨ c1, hc1 ⟩
                split
                · rename_i hrbrack
                  step as ⟨ i7, hi7 ⟩
                  step as ⟨ c2, hc2 ⟩
                  have hidx_lt_len : idx.val < log.length := by scalar_tac
                  have hi7_lt_len : idx.val + 1 < log.length := by scalar_tac
                  have hc2' : c2 = log.val[idx.val + 1]'hi7_lt_len := by
                    simpa [hi7] using hc2
                  constructor
                  · intro hcol2
                    have hcol2' : c2 = 58#u8 := by simpa using hcol2
                    refine ⟨herr, hafter_lt_stop, hafter_lt_len, Or.inr ⟨hch'.symm.trans hlbrack_neg,
                      idx.val, by scalar_tac, by scalar_tac,
                      fun j hj h1 h2 => hidx.2.2.1 j hj (by scalar_tac) h2,
                      hidx_lt_len, hi7_lt_len, hc1.symm.trans hrbrack, hc2'.symm.trans hcol2'⟩⟩
                  · rintro ⟨_, _, _, hc | ⟨_, idx', hgt', hlt', hall', h1', h2', hrb', hcol'⟩⟩
                    · exact False.elim (hncolon (hch'.trans hc))
                    · have hidx'_ce : IsCodeEnd log.val i4.val line_stop.val idx' := by
                        refine ⟨by scalar_tac, by scalar_tac,
                          fun j hj h1 h2 => hall' j hj (by scalar_tac) h2, ?_⟩
                        intro _ _ hu
                        rw [hrb'] at hu
                        rcases hu with ⟨h1, h2⟩ | ⟨h1, h2⟩ <;> scalar_tac
                      have heq : idx.val = idx' := IsCodeEnd.unique_le hstop hidx hidx'_ce
                      have : c2 = 58#u8 := by
                        rw [hc2']
                        simpa [heq] using hcol'
                      simpa using this
                · rename_i hnrbrack
                  simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                  rintro ⟨_, _, _, hc | ⟨_, idx', hgt', hlt', hall', h1', h2', hrb', _⟩⟩
                  · exact hncolon (hch'.trans hc)
                  · have hidx'_ce : IsCodeEnd log.val i4.val line_stop.val idx' := by
                      refine ⟨by scalar_tac, by scalar_tac,
                        fun j hj h1 h2 => hall' j hj (by scalar_tac) h2, ?_⟩
                      intro _ _ hu
                      rw [hrb'] at hu
                      rcases hu with ⟨h1, h2⟩ | ⟨h1, h2⟩ <;> scalar_tac
                    have heq : idx.val = idx' := IsCodeEnd.unique_le hstop hidx hidx'_ce
                    exact hnrbrack (by rw [hc1]; simpa [heq] using hrb')
              · rename_i hi5_le
                simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                rintro ⟨_, _, _, hc | ⟨_, idx', hgt', hlt', hall', h1', h2', hrb', _⟩⟩
                · exact hncolon (hch'.trans hc)
                · have hidx'_ce : IsCodeEnd log.val i4.val line_stop.val idx' := by
                    refine ⟨by scalar_tac, by scalar_tac,
                      fun j hj h1 h2 => hall' j hj (by scalar_tac) h2, ?_⟩
                    intro _ _ hu
                    rw [hrb'] at hu
                    rcases hu with ⟨h1, h2⟩ | ⟨h1, h2⟩ <;> scalar_tac
                  have heq : idx.val = idx' := IsCodeEnd.unique_le hstop hidx hidx'_ce
                  exact hi5_le (by scalar_tac)
            · rename_i hidx_ge
              simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              rintro ⟨_, _, _, hc | ⟨_, idx', hgt', hlt', hall', h1', h2', hrb', _⟩⟩
              · exact hncolon (hch'.trans hc)
              · have hidx'_ce : IsCodeEnd log.val i4.val line_stop.val idx' := by
                  refine ⟨by scalar_tac, by scalar_tac,
                    fun j hj h1 h2 => hall' j hj (by scalar_tac) h2, ?_⟩
                  intro _ _ hu
                  rw [hrb'] at hu
                  rcases hu with ⟨h1, h2⟩ | ⟨h1, h2⟩ <;> scalar_tac
                have heq : idx.val = idx' := IsCodeEnd.unique_le hstop hidx hidx'_ce
                exact hidx_ge (by scalar_tac)
          · rename_i hidx_le
            simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            rintro ⟨_, _, _, hc | ⟨_, idx', hgt', hlt', hall', h1', h2', hrb', _⟩⟩
            · exact hncolon (hch'.trans hc)
            · have hidx'_ce : IsCodeEnd log.val i4.val line_stop.val idx' := by
                refine ⟨by scalar_tac, by scalar_tac,
                  fun j hj h1 h2 => hall' j hj (by scalar_tac) h2, ?_⟩
                intro _ _ hu
                rw [hrb'] at hu
                rcases hu with ⟨h1, h2⟩ | ⟨h1, h2⟩ <;> scalar_tac
              have heq : idx.val = idx' := IsCodeEnd.unique_le hstop hidx hidx'_ce
              exact hidx_le (by scalar_tac)
  · rename_i hbf
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro ⟨herr, _⟩
    exact hbf (hb.mpr herr)

theorem starts_with_warning_exact_spec (log : Slice Std.U8) (line : Std.Usize) :
    starts_with_warning log line ⦃ b => b = true ↔ StartsWithWarning log.val line.val ⦄ := by
  unfold starts_with_warning StartsWithWarning
  apply WP.spec_mono (holds_at_exact_spec log line gate.failure_points.WARNING)
  intro b hb
  rw [fp_warning_val] at hb
  exact hb

theorem skip_spaces_loop_exact_spec (log : Slice Std.U8) (line line_stop index : Std.Usize)
    (hstop : line_stop.val ≤ log.length) (h1 : line.val ≤ index.val) (h2 : index.val ≤ line_stop.val)
    (hpre : ∀ j (hj : j < log.length), line.val ≤ j → j < index.val → log.val[j] = 32#u8) :
    skip_spaces_loop log line_stop index ⦃ r => IsAfterSpaces log.val line.val line_stop.val r.val ⦄ := by
  unfold skip_spaces_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => line_stop.val - i.val)
    (fun (i : Std.Usize) => line.val ≤ i.val ∧ i.val ≤ line_stop.val ∧
      ∀ j (hj : j < log.length), line.val ≤ j → j < i.val → log.val[j] = 32#u8)
  · rintro i ⟨hi1, hi2, hipre⟩
    unfold skip_spaces_loop.body
    split
    · rename_i hlt
      step as ⟨ b, hb ⟩
      split
      · rename_i hsp
        step as ⟨ i1, hi1' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hlj hji
        by_cases hjlt : j < i.val
        · exact hipre j hj hlj hjlt
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hb]; exact hsp
      · rename_i hnsp
        simp only [WP.spec_ok]
        refine ⟨hi1, hi2, hipre, ?_⟩
        intro _ _
        rw [← hb]; exact hnsp
    · rename_i hge
      simp only [WP.spec_ok]
      refine ⟨hi1, hi2, hipre, fun hlt => False.elim (by scalar_tac)⟩
  · exact ⟨h1, h2, hpre⟩

theorem skip_spaces_exact_spec (log : Slice Std.U8) (line line_stop : Std.Usize)
    (hle : line.val ≤ line_stop.val) (hstop : line_stop.val ≤ log.length) :
    skip_spaces log line line_stop ⦃ r => IsAfterSpaces log.val line.val line_stop.val r.val ⦄ :=
  skip_spaces_loop_exact_spec log line line_stop line hstop (Nat.le_refl _) hle
    (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

theorem arrow_location_exact_spec (log : Slice Std.U8) («at» line_stop : Std.Usize) :
    arrow_location log «at» line_stop ⦃ o =>
      match o with
      | some loc => HoldsAt log.val «at».val ArrowBytes ∧
          loc.val = «at».val + ArrowBytes.length ∧ loc.val ≤ line_stop.val
      | none => ¬ (HoldsAt log.val «at».val ArrowBytes ∧
          «at».val + ArrowBytes.length ≤ line_stop.val) ⦄ := by
  unfold arrow_location
  apply WP.spec_bind (holds_at_exact_spec log «at» gate.failure_points.ARROW)
  intro b hb
  rw [fp_arrow_val] at hb
  split
  · rename_i hbt
    have harrow := hb.mp hbt
    have harrow_len : (Slice.len gate.failure_points.ARROW).val = ArrowBytes.length :=
      slice_len_eq fp_arrow_val
    have harrow_fit : «at».val + ArrowBytes.length ≤ log.length :=
      Nat.sub_zero ArrowBytes.length ▸ harrow.2.2.1
    step as ⟨ i1, hi1 ⟩
    split
    · step as ⟨ i3, hi3 ⟩
      exact ⟨harrow, by scalar_tac, by scalar_tac⟩
    · simp only [WP.spec_ok]
      intro ⟨_, hle⟩
      exact absurd hle (by scalar_tac)
  · rename_i hbf
    simp only [WP.spec_ok]
    intro ⟨harrow, _⟩
    exact hbf (hb.mpr harrow)

theorem panic_location_exact_spec (log : Slice Std.U8) («at» line_stop : Std.Usize) :
    panic_location log «at» line_stop ⦃ o =>
      match o with
      | some loc => HoldsAt log.val «at».val PanickedAtBytes ∧
          loc.val = «at».val + PanickedAtBytes.length ∧ loc.val ≤ line_stop.val
      | none => ¬ (HoldsAt log.val «at».val PanickedAtBytes ∧
          «at».val + PanickedAtBytes.length ≤ line_stop.val) ⦄ := by
  unfold panic_location
  apply WP.spec_bind (holds_at_exact_spec log «at» gate.failure_points.PANICKED_AT)
  intro b hb
  rw [fp_panicked_at_val] at hb
  split
  · rename_i hbt
    have hp := hb.mp hbt
    have hp_len : (Slice.len gate.failure_points.PANICKED_AT).val = PanickedAtBytes.length :=
      slice_len_eq fp_panicked_at_val
    have hp_fit : «at».val + PanickedAtBytes.length ≤ log.length :=
      Nat.sub_zero PanickedAtBytes.length ▸ hp.2.2.1
    step as ⟨ i1, hi1 ⟩
    split
    · step as ⟨ i3, hi3 ⟩
      exact ⟨hp, by scalar_tac, by scalar_tac⟩
    · simp only [WP.spec_ok]
      intro ⟨_, hle⟩
      exact absurd hle (by scalar_tac)
  · rename_i hbf
    simp only [WP.spec_ok]
    intro ⟨hp, _⟩
    exact hbf (hb.mpr hp)

theorem location_names_exact_spec (log : Slice Std.U8) (location location_end : Std.Usize)
    (path : Slice Std.U8) (start «end» : Std.Usize) :
    location_names log location location_end path start «end» ⦃ b =>
      b = true ↔ LocationNames log.val location.val location_end.val path.val start.val «end».val ⦄ := by
  unfold location_names LocationNames
  apply WP.spec_bind (find_byte_exact_spec log location location_end 58#u8)
  intro file_end hfe
  split
  · rename_i hse
    split
    · rename_i hfl
      step as ⟨ i, hi ⟩
      step as ⟨ i1, hi1 ⟩
      split
      · rename_i heq
        apply WP.spec_mono (holds_range_at_exact_spec log location path start «end»)
        intro b hb
        rw [hb]
        constructor
        · intro hholds
          exact ⟨file_end.val, hfe, by scalar_tac, by scalar_tac, by scalar_tac, hholds⟩
        · rintro ⟨_, _, _, _, _, hholds⟩
          exact hholds
      · rename_i hne
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨fe', hfe', _, _, hdiff', _⟩
        have heq_fe : file_end.val = fe' := IsFirstByte.unique hfe hfe'
        exact hne (UScalar.eq_of_val_eq (by scalar_tac))
    · rename_i hfl_lt
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨fe', hfe', _, hle', _, _⟩
      have heq_fe : file_end.val = fe' := IsFirstByte.unique hfe hfe'
      exact hfl_lt (by scalar_tac)
  · rename_i hse_gt
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨_, _, hse', _, _, _⟩
    exact hse_gt (by scalar_tac)

private theorem panic_names_from_ge {log : List Std.U8} {lineStop : Nat} {path : List Std.U8}
    {s e at_ : Nat} (hge : lineStop ≤ at_) (hp : PanicNamesFrom log lineStop path s e at_) : False := by
  cases hp with
  | hit hlt _ _ _ _ _ => exact Nat.not_lt_of_ge hge hlt
  | skipMatch hlt _ _ _ _ _ _ => exact Nat.not_lt_of_ge hge hlt
  | step hlt _ _ => exact Nat.not_lt_of_ge hge hlt

theorem panic_names_loop_exact_spec (log : Slice Std.U8) (line_stop : Std.Usize)
    (path : Slice Std.U8) (start «end» «at» : Std.Usize) :
    panic_names_loop log line_stop path start «end» «at» ⦃ b =>
      b = true ↔ PanicNamesFrom log.val line_stop.val path.val start.val «end».val «at».val ⦄ := by
  unfold panic_names_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => line_stop.val - i.val)
    (fun (i : Std.Usize) =>
      PanicNamesFrom log.val line_stop.val path.val start.val «end».val i.val ↔
      PanicNamesFrom log.val line_stop.val path.val start.val «end».val «at».val)
  · intro i hiff
    unfold panic_names_loop.body
    split
    · rename_i hlt
      apply WP.spec_bind (panic_location_exact_spec log i line_stop)
      intro o ho
      cases o with
      | none =>
        step as ⟨ i1, hi1 ⟩
        refine ⟨?_, by scalar_tac⟩
        have hstep : PanicNamesFrom log.val line_stop.val path.val start.val «end».val i1.val ↔
            PanicNamesFrom log.val line_stop.val path.val start.val «end».val i.val := by
          constructor
          · intro hp1
            exact PanicNamesFrom.step (by scalar_tac) ho (by rw [← hi1]; exact hp1)
          · intro hpi
            cases hpi with
            | hit _ hholds hloc hle _ _ => exact False.elim (ho ⟨hholds, hloc ▸ hle⟩)
            | skipMatch _ hholds hloc hle _ _ _ => exact False.elim (ho ⟨hholds, hloc ▸ hle⟩)
            | step _ _ hp1 => rw [hi1]; exact hp1
        exact hstep.trans hiff
      | some loc =>
        obtain ⟨hp, hloc_eq, hloc_le⟩ := ho
        apply WP.spec_bind (find_byte_exact_spec log loc line_stop 32#u8)
        intro loc_end hle
        apply WP.spec_bind (location_names_exact_spec log loc loc_end path start «end»)
        intro b hb
        split
        · rename_i hbt
          simp only [WP.spec_ok, true_iff]
          exact hiff.mp (PanicNamesFrom.hit (by scalar_tac) hp hloc_eq hloc_le hle (hb.mp hbt))
        · rename_i hbf
          have hnot_loc : ¬ LocationNames log.val loc.val loc_end.val path.val start.val «end».val :=
            fun h => hbf (hb.mpr h)
          simp only [WP.spec_ok]
          have hle_pos : loc.val ≤ loc_end.val := hle.2.1 hloc_le
          have hi_lt_loc : i.val < loc.val := by
            have : PanickedAtBytes.length = 12 := rfl
            scalar_tac
          refine ⟨?_, by scalar_tac⟩
          have hstep : PanicNamesFrom log.val line_stop.val path.val start.val «end».val loc_end.val ↔
              PanicNamesFrom log.val line_stop.val path.val start.val «end».val i.val := by
            constructor
            · intro hpe
              exact PanicNamesFrom.skipMatch (by scalar_tac) hp hloc_eq hloc_le hle hnot_loc hpe
            · intro hpi
              cases hpi with
              | hit _ _ hloc' _ hle' hnames' =>
                have hloc_eq' : loc.val = _ := hloc_eq.trans hloc'.symm
                rw [hloc_eq'] at hle
                have hle_eq : loc_end.val = _ := IsFirstByte.unique hle hle'
                rw [← hloc_eq', ← hle_eq] at hnames'
                exact False.elim (hnot_loc hnames')
              | skipMatch _ _ hloc' _ hle' _ hnext' =>
                have hloc_eq' : loc.val = _ := hloc_eq.trans hloc'.symm
                rw [hloc_eq'] at hle
                have hle_eq : loc_end.val = _ := IsFirstByte.unique hle hle'
                rw [hle_eq]
                exact hnext'
              | step _ hno _ =>
                exact False.elim (hno ⟨hp, hloc_eq ▸ hloc_le⟩)
          exact hstep.trans hiff
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro hp
      exact panic_names_from_ge (by scalar_tac) (hiff.mpr hp)
  · exact Iff.rfl

theorem panic_names_exact_spec (log : Slice Std.U8) (line line_stop : Std.Usize)
    (path : Slice Std.U8) (start «end» : Std.Usize) :
    panic_names log line line_stop path start «end» ⦃ b =>
      b = true ↔ PanicNamesFrom log.val line_stop.val path.val start.val «end».val line.val ⦄ :=
  panic_names_loop_exact_spec log line_stop path start «end» line

theorem base_name_start_loop_exact_spec (text : Slice Std.U8) (start «end» index : Std.Usize)
    (h1 : start.val ≤ index.val) (h2 : index.val ≤ «end».val) (h3 : «end».val ≤ text.length)
    (hpost : ∀ j (hj : j < text.length), index.val ≤ j → j < «end».val → text.val[j] ≠ 47#u8) :
    base_name_start_loop text start index ⦃ r => IsBaseNameStart text.val start.val «end».val r.val ⦄ := by
  unfold base_name_start_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val ∧ i.val ≤ «end».val ∧
      ∀ j (hj : j < text.length), i.val ≤ j → j < «end».val → text.val[j] ≠ 47#u8)
  · rintro i ⟨hi1, hi2, hipost⟩
    unfold base_name_start_loop.body
    split
    · rename_i hgt
      step as ⟨ i1, hi1' ⟩
      step as ⟨ b, hb ⟩
      split
      · rename_i hslash
        simp only [WP.spec_ok]
        refine ⟨hi1, hi2, hipost, ?_⟩
        intro _
        refine ⟨by scalar_tac, ?_⟩
        have hb' : b = text.val[i.val - 1]'(by scalar_tac) := by simpa [hi1'] using hb
        rw [← hb']; exact hslash
      · rename_i hnslash
        simp only [WP.spec_ok]
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hji hjend
        by_cases hjeq : j = i1.val
        · subst hjeq
          rw [← hb]; exact hnslash
        · exact hipost j hj (by scalar_tac) hjend
    · rename_i hle
      simp only [WP.spec_ok]
      have hieq : i.val = start.val := by scalar_tac
      refine ⟨Nat.le_refl _, by scalar_tac, ?_, fun hlt => False.elim (Nat.lt_irrefl _ hlt)⟩
      intro j hj hsj hjend
      exact hipost j hj (by scalar_tac) hjend
  · exact ⟨h1, h2, hpost⟩

theorem base_name_start_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize)
    (h1 : start.val ≤ «end».val) (h2 : «end».val ≤ text.length) :
    base_name_start text start «end» ⦃ r => IsBaseNameStart text.val start.val «end».val r.val ⦄ :=
  base_name_start_loop_exact_spec text start «end» «end» h1 (Nat.le_refl _) h2
    (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

theorem log_contains_loop_exact_spec (log text : Slice Std.U8) (start «end» «at» : Std.Usize)
    (hpre : ∀ k, k < «at».val → ¬ HoldsRangeAt log.val k text.val start.val «end».val) :
    log_contains_loop log text start «end» «at» ⦃ b =>
      b = true ↔ LogContains log.val text.val start.val «end».val ⦄ := by
  unfold log_contains_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => log.length - i.val)
    (fun (i : Std.Usize) => ∀ k, k < i.val → ¬ HoldsRangeAt log.val k text.val start.val «end».val)
  · intro i hipre
    unfold log_contains_loop.body
    dsimp only
    split
    · rename_i hlt
      apply WP.spec_bind (holds_range_at_exact_spec log i text start «end»)
      intro b hb
      split
      · rename_i hbt
        simp only [WP.spec_ok, true_iff]
        exact ⟨i.val, by scalar_tac, hb.mp hbt⟩
      · rename_i hbf
        step as ⟨ i1, hi1 ⟩
        refine ⟨?_, by scalar_tac⟩
        intro k hk
        by_cases hklt : k < i.val
        · exact hipre k hklt
        · have hkeq : k = i.val := by scalar_tac
          subst hkeq
          intro hholds
          exact hbf (hb.mpr hholds)
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨k, hklen, hholds⟩
      exact hipre k (Nat.lt_of_lt_of_le hklen (by scalar_tac)) hholds
  · exact hpre

theorem log_contains_exact_spec (log text : Slice Std.U8) (start «end» : Std.Usize) :
    log_contains log text start «end» ⦃ b =>
      b = true ↔ LogContains log.val text.val start.val «end».val ⦄ :=
  log_contains_loop_exact_spec log text start «end» 0#usize
    (fun _ hk => False.elim (Nat.not_lt_zero _ hk))

theorem log_names_file_loop_exact_spec (log path : Slice Std.U8) (start «end» : Std.Usize)
    (in_error : Bool) (line : Std.Usize)
    (hstart : line.val < log.length → IsLineStartFrom log.val 0 line.val)
    (herr : in_error = true ↔ InErrorBefore log.val line.val)
    (hpre : ∀ l ls, IsLine log.val l ls → l < line.val →
      ¬ LineNamesFile log.val path.val start.val «end».val l ls) :
    log_names_file_loop log path start «end» in_error line ⦃ b =>
      b = true ↔ LogNamesFile log.val path.val start.val «end».val ⦄ := by
  unfold log_names_file_loop
  apply loop.spec_decr_nat (fun (p : Bool × Std.Usize) => log.length - p.2.val)
    (fun (p : Bool × Std.Usize) =>
      (p.2.val < log.length → IsLineStartFrom log.val 0 p.2.val) ∧
      (p.1 = true ↔ InErrorBefore log.val p.2.val) ∧
      ∀ l ls, IsLine log.val l ls → l < p.2.val →
        ¬ LineNamesFile log.val path.val start.val «end».val l ls)
  · rintro ⟨ie, i⟩ ⟨histart, hierr, hipre⟩
    unfold log_names_file_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < log.length := by scalar_tac
      have hile : i.val ≤ log.length := Nat.le_of_lt hilt
      have hisf : IsLineStartFrom log.val 0 i.val := histart hilt
      apply WP.spec_bind (line_end_exact_spec log i hile)
      intro line_stop hstop
      have hline_i : IsLine log.val i.val line_stop.val := ⟨hilt, hisf, hstop⟩
      -- 行 i で一致しなかったときに、行末で終わる / 次の行へ進む共通補題（純粋命題）
      have htail_end : ∀
          (hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val),
          log.length ≤ line_stop.val → ¬ LogNamesFile log.val path.val start.val «end».val := by
        intro hnot_i hstop_ge
        rintro ⟨l, ls, hline, hln⟩
        by_cases hlt_i : l < i.val
        · exact hipre l ls hline hlt_i hln
        · have hi_le : i.val ≤ l := Nat.le_of_not_lt hlt_i
          have hline_from_i : IsLineFrom log.val i.val l ls := by
            rcases hline.2.1.2 with rfl | hnl
            · exact ⟨hline.1, ⟨hi_le, Or.inl (Nat.eq_zero_of_le_zero hi_le).symm⟩, hline.2.2⟩
            · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
          have ⟨hleq, hlseq⟩ := IsLineFrom.not_gt_of_end_ge hstop hstop_ge hline_from_i
          subst hleq; subst hlseq
          exact hnot_i hln
      have htail_cont : ∀ (next_ie : Bool) (line1 : Std.Usize)
          (hstop_lt : line_stop.val < log.length)
          (hline1 : line1.val = line_stop.val + 1)
          (hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val)
          (hnext_ie : next_ie = true ↔ InErrorBefore log.val (line_stop.val + 1)),
          (line1.val < log.length → IsLineStartFrom log.val 0 line1.val) ∧
          (next_ie = true ↔ InErrorBefore log.val line1.val) ∧
          (∀ l ls, IsLine log.val l ls → l < line1.val →
            ¬ LineNamesFile log.val path.val start.val «end».val l ls) ∧
          log.length - line1.val < log.length - i.val := by
        intro next_ie line1 hstop_lt hline1 hnot_i hnext_ie
        refine ⟨?_, ?_, ?_, ?_⟩
        · intro _
          refine ⟨Nat.zero_le _, Or.inr ?_⟩
          rw [hline1]
          exact ⟨hstop_lt, Nat.succ_pos _, hstop.2.2.2 hstop_lt⟩
        · rw [hline1]; exact hnext_ie
        · intro l ls hline hl_lt
          by_cases hlt_i : l < i.val
          · exact hipre l ls hline hlt_i
          · have hi_le : i.val ≤ l := Nat.le_of_not_lt hlt_i
            by_cases heq_i : l = i.val
            · subst heq_i
              have heq_ls : ls = line_stop.val := IsLineEnd.unique hline.2.2 hstop
              subst heq_ls
              exact hnot_i
            · have hi_lt : i.val < l := Nat.lt_of_le_of_ne hi_le (Ne.symm heq_i)
              have hline_from_i : IsLineFrom log.val i.val l ls := by
                rcases hline.2.1.2 with rfl | hnl
                · exact False.elim (Nat.not_lt_zero _ hi_lt)
                · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
              have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hstop hline_from_i hi_lt
              exact False.elim (Nat.not_lt_of_ge htail.2.1.1 (hline1 ▸ hl_lt))
        · exact Nat.sub_lt_sub_left hilt
            (Nat.lt_of_le_of_lt hstop.1 (hline1 ▸ Nat.lt_succ_self _))
      -- InErrorBefore の 1 行進めたときの変化の補助補題
      have hno_between : ∀ w wStop, IsLine log.val w wStop → i.val < w → w < line_stop.val + 1 → False := by
        intro w wStop hw hgt hlt'
        have hw_from_i : IsLineFrom log.val i.val w wStop := by
          rcases hw.2.1.2 with rfl | hnl
          · exact False.elim (Nat.not_lt_zero _ hgt)
          · exact ⟨hw.1, ⟨Nat.le_of_lt hgt, Or.inr hnl⟩, hw.2.2⟩
        have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hstop hw_from_i hgt
        exact Nat.not_lt_of_ge htail.2.1.1 hlt'
      apply WP.spec_bind (error_heading_exact_spec log i line_stop hstop.2.1)
      intro b_err hb_err
      split
      · rename_i hert
        have herr_i : IsErrorHeading log.val i.val line_stop.val := hb_err.mp hert
        apply WP.spec_bind (panic_names_exact_spec log i line_stop path start «end»)
        intro bp hbp
        split
        · rename_i hbpt
          simp only [WP.spec_ok, true_iff]
          exact ⟨i.val, line_stop.val, hline_i, Or.inr (hbp.mp hbpt)⟩
        · rename_i hbpf
          have hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val := by
            rintro (⟨_, loc, harrow, _⟩ | hp)
            · exact not_arrow_and_error harrow herr_i
            · exact hbpf (hbp.mpr hp)
          split
          · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            exact htail_end hnot_i (by scalar_tac)
          · step as ⟨ line1, hline1 ⟩
            simpa only [eq_self] using htail_cont true line1 (by scalar_tac) hline1 hnot_i (by
              simp only [true_iff]
              exact ⟨i.val, line_stop.val, hline_i, Nat.lt_of_le_of_lt hstop.1 (Nat.lt_succ_self _),
                herr_i, fun w wStop hw hgt hlt' => False.elim (hno_between w wStop hw hgt hlt')⟩)
      · rename_i herf
        have hnot_err_i : ¬ IsErrorHeading log.val i.val line_stop.val := fun h => herf (hb_err.mpr h)
        apply WP.spec_bind (starts_with_warning_exact_spec log i)
        intro b_warn hb_warn
        split
        · rename_i hwt
          have hwarn_i : StartsWithWarning log.val i.val := hb_warn.mp hwt
          apply WP.spec_bind (panic_names_exact_spec log i line_stop path start «end»)
          intro bp hbp
          split
          · rename_i hbpt
            simp only [WP.spec_ok, true_iff]
            exact ⟨i.val, line_stop.val, hline_i, Or.inr (hbp.mp hbpt)⟩
          · rename_i hbpf
            have hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val := by
              rintro (⟨_, loc, harrow, _⟩ | hp)
              · exact not_arrow_and_warning harrow hwarn_i
              · exact hbpf (hbp.mpr hp)
            split
            · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              exact htail_end hnot_i (by scalar_tac)
            · step as ⟨ line1, hline1 ⟩
              simpa only [Bool.false_eq_true] using htail_cont false line1 (by scalar_tac) hline1 hnot_i (by
                simp only [Bool.false_eq_true, false_iff]
                rintro ⟨eh, ehStop, heh_line, heh_lt, heh_err, hnowarn⟩
                by_cases heh_lt_i : eh < i.val
                · exact hnowarn i.val line_stop.val hline_i heh_lt_i
                    (Nat.lt_of_le_of_lt hstop.1 (Nat.lt_succ_self _)) hwarn_i
                · by_cases heh_eq_i : eh = i.val
                  · subst heh_eq_i
                    have heq := IsLineEnd.unique heh_line.2.2 hstop
                    subst heq
                    exact not_error_and_warning heh_err hwarn_i
                  · exact hno_between eh ehStop heh_line
                      (Nat.lt_of_le_of_ne (Nat.le_of_not_lt heh_lt_i) (Ne.symm heh_eq_i)) heh_lt)
        · rename_i hwf
          have hnot_warn_i : ¬ StartsWithWarning log.val i.val := fun h => hwf (hb_warn.mpr h)
          have hpreserve_ie : ie = true ↔ InErrorBefore log.val (line_stop.val + 1) := by
            rw [hierr]
            constructor
            · rintro ⟨eh, ehStop, heh_line, heh_lt, heh_err, hnowarn⟩
              refine ⟨eh, ehStop, heh_line,
                Nat.lt_trans heh_lt (Nat.lt_of_le_of_lt hstop.1 (Nat.lt_succ_self _)), heh_err, ?_⟩
              intro w wStop hw hgt hlt'
              by_cases hw_lt : w < i.val
              · exact hnowarn w wStop hw hgt hw_lt
              · by_cases hw_eq : w = i.val
                · subst hw_eq; exact hnot_warn_i
                · exact False.elim (hno_between w wStop hw
                    (Nat.lt_of_le_of_ne (Nat.le_of_not_lt hw_lt) (Ne.symm hw_eq)) hlt')
            · rintro ⟨eh, ehStop, heh_line, heh_lt, heh_err, hnowarn⟩
              have heh_lt_i : eh < i.val := by
                by_contra hge_i
                have hi_le : i.val ≤ eh := Nat.le_of_not_lt hge_i
                by_cases heq_i : eh = i.val
                · subst heq_i
                  have heq := IsLineEnd.unique heh_line.2.2 hstop
                  subst heq
                  exact hnot_err_i heh_err
                · exact hno_between eh ehStop heh_line (Nat.lt_of_le_of_ne hi_le (Ne.symm heq_i)) heh_lt
              refine ⟨eh, ehStop, heh_line, heh_lt_i, heh_err, ?_⟩
              intro w wStop hw hgt hw_lt
              exact hnowarn w wStop hw hgt
                (Nat.lt_trans hw_lt (Nat.lt_of_le_of_lt hstop.1 (Nat.lt_succ_self _)))
          split
          · rename_i hiet
            have hin_err : InErrorBefore log.val i.val := hierr.mp hiet
            apply WP.spec_bind (skip_spaces_exact_spec log i line_stop hstop.1 hstop.2.1)
            intro sp hsp
            apply WP.spec_bind (arrow_location_exact_spec log sp line_stop)
            intro o ho
            cases o with
            | none =>
              apply WP.spec_bind (panic_names_exact_spec log i line_stop path start «end»)
              intro bp hbp
              split
              · rename_i hbpt
                simp only [WP.spec_ok, true_iff]
                exact ⟨i.val, line_stop.val, hline_i, Or.inr (hbp.mp hbpt)⟩
              · rename_i hbpf
                have hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val := by
                  rintro (⟨_, loc, ⟨pos, hpos_ge, hpos_sp, harrow, hloc_eq, hloc_le⟩, _⟩ | hp)
                  · have hpos_as : IsAfterSpaces log.val i.val line_stop.val pos := by
                      have hpos_lt : pos < line_stop.val := by
                        have : ArrowBytes.length = 4 := rfl
                        scalar_tac
                      refine ⟨hpos_ge, Nat.le_of_lt hpos_lt, hpos_sp, ?_⟩
                      intro _ hpos_len
                      obtain ⟨_, hdash⟩ := holds_at_idx harrow (k := 0) (by decide)
                      simp only [Nat.add_zero, ArrowBytes] at hdash
                      rw [hdash]; decide
                    have hsp_eq : sp.val = pos := IsAfterSpaces.unique hstop.2.1 hsp hpos_as
                    rw [← hsp_eq] at harrow hloc_eq
                    exact ho ⟨harrow, hloc_eq ▸ hloc_le⟩
                  · exact hbpf (hbp.mpr hp)
                split
                · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                  exact htail_end hnot_i (by scalar_tac)
                · step as ⟨ line1, hline1 ⟩
                  exact htail_cont ie line1 (by scalar_tac) hline1 hnot_i hpreserve_ie
            | some loc =>
              obtain ⟨harrow, hloc_eq, hloc_le⟩ := ho
              apply WP.spec_bind (location_names_exact_spec log loc line_stop path start «end»)
              intro bl hbl
              split
              · rename_i hblt
                simp only [WP.spec_ok, true_iff]
                exact ⟨i.val, line_stop.val, hline_i,
                  Or.inl ⟨hin_err, loc.val, ⟨sp.val, hsp.1, hsp.2.2.1, harrow, hloc_eq, hloc_le⟩,
                    hbl.mp hblt⟩⟩
              · rename_i hblf
                apply WP.spec_bind (panic_names_exact_spec log i line_stop path start «end»)
                intro bp hbp
                split
                · rename_i hbpt
                  simp only [WP.spec_ok, true_iff]
                  exact ⟨i.val, line_stop.val, hline_i, Or.inr (hbp.mp hbpt)⟩
                · rename_i hbpf
                  have hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val := by
                    rintro (⟨_, loc', ⟨pos', hpos_ge, hpos_sp, harrow', hloc_eq', hloc_le'⟩, hnames'⟩ | hp)
                    · have hpos_as : IsAfterSpaces log.val i.val line_stop.val pos' := by
                        have hpos_lt : pos' < line_stop.val := by
                          have : ArrowBytes.length = 4 := rfl
                          scalar_tac
                        refine ⟨hpos_ge, Nat.le_of_lt hpos_lt, hpos_sp, ?_⟩
                        intro _ hpos_len
                        obtain ⟨_, hdash⟩ := holds_at_idx harrow' (k := 0) (by decide)
                        simp only [Nat.add_zero, ArrowBytes] at hdash
                        rw [hdash]; decide
                      have hsp_eq : sp.val = pos' := IsAfterSpaces.unique hstop.2.1 hsp hpos_as
                      have hloc_same : loc.val = loc' := by rw [hloc_eq, hloc_eq', hsp_eq]
                      rw [← hloc_same] at hnames'
                      exact hblf (hbl.mpr hnames')
                    · exact hbpf (hbp.mpr hp)
                  split
                  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                    exact htail_end hnot_i (by scalar_tac)
                  · step as ⟨ line1, hline1 ⟩
                    exact htail_cont ie line1 (by scalar_tac) hline1 hnot_i hpreserve_ie
          · rename_i hief
            apply WP.spec_bind (panic_names_exact_spec log i line_stop path start «end»)
            intro bp hbp
            split
            · rename_i hbpt
              simp only [WP.spec_ok, true_iff]
              exact ⟨i.val, line_stop.val, hline_i, Or.inr (hbp.mp hbpt)⟩
            · rename_i hbpf
              have hnot_i : ¬ LineNamesFile log.val path.val start.val «end».val i.val line_stop.val := by
                rintro (⟨hin, _⟩ | hp)
                · exact hief (hierr.mpr hin)
                · exact hbpf (hbp.mpr hp)
              split
              · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                exact htail_end hnot_i (by scalar_tac)
              · step as ⟨ line1, hline1 ⟩
                exact htail_cont ie line1 (by scalar_tac) hline1 hnot_i hpreserve_ie
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨l, ls, hline, hln⟩
      exact hipre l ls hline (Nat.lt_of_lt_of_le hline.1 (by scalar_tac)) hln
  · exact ⟨hstart, herr, hpre⟩

theorem log_names_file_exact_spec (log path : Slice Std.U8) (start «end» : Std.Usize) :
    log_names_file log path start «end» ⦃ b =>
      b = true ↔ LogNamesFile log.val path.val start.val «end».val ⦄ :=
  log_names_file_loop_exact_spec log path start «end» false 0#usize
    (fun _ => ⟨Nat.le_refl _, Or.inl rfl⟩)
    (by
      simp only [Bool.false_eq_true, false_iff]
      rintro ⟨_, _, _, hlt, _, _⟩
      exact Nat.not_lt_zero _ hlt)
    (fun _ _ _ hlt => False.elim (Nat.not_lt_zero _ hlt))

theorem ends_with_rs_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    ends_with_rs text start «end» ⦃ b => b = true ↔ LineEndsWith text.val start.val «end».val RsBytes ⦄ := by
  unfold ends_with_rs
  apply WP.spec_mono (line_ends_with_exact_spec text start «end» gate.failure_points.RS)
  intro b hb
  rw [fp_rs_val] at hb
  exact hb

theorem ends_with_qnt_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    ends_with_qnt text start «end» ⦃ b => b = true ↔ LineEndsWith text.val start.val «end».val QntBytes ⦄ := by
  unfold ends_with_qnt
  apply WP.spec_mono (line_ends_with_exact_spec text start «end» gate.failure_points.QNT)
  intro b hb
  rw [fp_qnt_val] at hb
  exact hb

theorem failure_points_at_change_loop_exact_spec (log changed : Slice Std.U8) (start : Std.Usize)
    (hstart : start.val < changed.length → IsLineStartFrom changed.val 0 start.val)
    (hpre : ∀ s e, IsLine changed.val s e → s < start.val →
      ¬ ((LineEndsWith changed.val s e RsBytes ∧ LogNamesFile log.val changed.val s e) ∨
         (LineEndsWith changed.val s e QntBytes ∧
          ∃ b, IsBaseNameStart changed.val s e b ∧ LogContains log.val changed.val b e))) :
    failure_points_at_change_loop log changed start ⦃ b =>
      b = true ↔ FailurePointsAtChange log.val changed.val ⦄ := by
  unfold failure_points_at_change_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val)
    (fun (i : Std.Usize) =>
      (i.val < changed.length → IsLineStartFrom changed.val 0 i.val) ∧
      ∀ s e, IsLine changed.val s e → s < i.val →
        ¬ ((LineEndsWith changed.val s e RsBytes ∧ LogNamesFile log.val changed.val s e) ∨
           (LineEndsWith changed.val s e QntBytes ∧
            ∃ b, IsBaseNameStart changed.val s e b ∧ LogContains log.val changed.val b e)))
  · rintro i ⟨histart, hipre⟩
    unfold failure_points_at_change_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < changed.length := by scalar_tac
      have hile : i.val ≤ changed.length := Nat.le_of_lt hilt
      have hisf : IsLineStartFrom changed.val 0 i.val := histart hilt
      apply WP.spec_bind (line_end_exact_spec changed i hile)
      intro «end» hend
      have hline_i : IsLine changed.val i.val «end».val := ⟨hilt, hisf, hend⟩
      have hadvance_end : ∀
          (hnot_i : ¬ ((LineEndsWith changed.val i.val «end».val RsBytes ∧
              LogNamesFile log.val changed.val i.val «end».val) ∨
            (LineEndsWith changed.val i.val «end».val QntBytes ∧
              ∃ b, IsBaseNameStart changed.val i.val «end».val b ∧
                LogContains log.val changed.val b «end».val))),
          changed.length ≤ «end».val → ¬ FailurePointsAtChange log.val changed.val := by
        intro hnot_i hend_ge
        rintro ⟨s, e, hline, hmatch⟩
        by_cases hlt_i : s < i.val
        · exact hipre s e hline hlt_i hmatch
        · have hi_le : i.val ≤ s := Nat.le_of_not_lt hlt_i
          have hline_from_i : IsLineFrom changed.val i.val s e := by
            rcases hline.2.1.2 with rfl | hnl
            · exact ⟨hline.1, ⟨hi_le, Or.inl (Nat.eq_zero_of_le_zero hi_le).symm⟩, hline.2.2⟩
            · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
          have ⟨hseq, heeq⟩ := IsLineFrom.not_gt_of_end_ge hend hend_ge hline_from_i
          subst hseq; subst heeq
          exact hnot_i hmatch
      have hadvance_cont : ∀ (i1 : Std.Usize)
          (hend_lt : «end».val < changed.length) (hi1 : i1.val = «end».val + 1)
          (hnot_i : ¬ ((LineEndsWith changed.val i.val «end».val RsBytes ∧
              LogNamesFile log.val changed.val i.val «end».val) ∨
            (LineEndsWith changed.val i.val «end».val QntBytes ∧
              ∃ b, IsBaseNameStart changed.val i.val «end».val b ∧
                LogContains log.val changed.val b «end».val))),
          (i1.val < changed.length → IsLineStartFrom changed.val 0 i1.val) ∧
          (∀ s e, IsLine changed.val s e → s < i1.val →
            ¬ ((LineEndsWith changed.val s e RsBytes ∧ LogNamesFile log.val changed.val s e) ∨
               (LineEndsWith changed.val s e QntBytes ∧
                ∃ b, IsBaseNameStart changed.val s e b ∧ LogContains log.val changed.val b e))) ∧
          changed.length - i1.val < changed.length - i.val := by
        intro i1 hend_lt hi1 hnot_i
        refine ⟨?_, ?_, ?_⟩
        · intro _
          refine ⟨Nat.zero_le _, Or.inr ?_⟩
          rw [hi1]
          exact ⟨hend_lt, Nat.succ_pos _, hend.2.2.2 hend_lt⟩
        · intro s e hline hs_lt
          by_cases hlt_i : s < i.val
          · exact hipre s e hline hlt_i
          · have hi_le : i.val ≤ s := Nat.le_of_not_lt hlt_i
            by_cases heq_i : s = i.val
            · subst heq_i
              have heq_e : e = «end».val := IsLineEnd.unique hline.2.2 hend
              subst heq_e
              exact hnot_i
            · have hi_lt : i.val < s := Nat.lt_of_le_of_ne hi_le (Ne.symm heq_i)
              have hline_from_i : IsLineFrom changed.val i.val s e := by
                rcases hline.2.1.2 with rfl | hnl
                · exact False.elim (Nat.not_lt_zero _ hi_lt)
                · exact ⟨hline.1, ⟨hi_le, Or.inr hnl⟩, hline.2.2⟩
              have ⟨_, htail⟩ := IsLineFrom.tail_of_gt hend hline_from_i hi_lt
              exact False.elim (Nat.not_lt_of_ge htail.2.1.1 (hi1 ▸ hs_lt))
        · exact Nat.sub_lt_sub_left hilt
            (Nat.lt_of_le_of_lt hend.1 (hi1 ▸ Nat.lt_succ_self _))
      apply WP.spec_bind (ends_with_rs_exact_spec changed i «end»)
      intro brs hbrs
      split
      · rename_i hbrst
        have hrs_i : LineEndsWith changed.val i.val «end».val RsBytes := hbrs.mp hbrst
        apply WP.spec_bind (log_names_file_exact_spec log changed i «end»)
        intro bln hbln
        split
        · rename_i hblnt
          simp only [WP.spec_ok, true_iff]
          exact ⟨i.val, «end».val, hline_i, Or.inl ⟨hrs_i, hbln.mp hblnt⟩⟩
        · rename_i hblnf
          have hnot_i : ¬ ((LineEndsWith changed.val i.val «end».val RsBytes ∧
              LogNamesFile log.val changed.val i.val «end».val) ∨
            (LineEndsWith changed.val i.val «end».val QntBytes ∧
              ∃ b, IsBaseNameStart changed.val i.val «end».val b ∧
                LogContains log.val changed.val b «end».val)) := by
            rintro (⟨_, hln⟩ | ⟨hqnt, _⟩)
            · exact hblnf (hbln.mpr hln)
            · exact not_rs_and_qnt hrs_i hqnt
          split
          · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            exact hadvance_end hnot_i (by scalar_tac)
          · step as ⟨ i1, hi1 ⟩
            exact hadvance_cont i1 (by scalar_tac) hi1 hnot_i
      · rename_i hbrsf
        have hnot_rs : ¬ LineEndsWith changed.val i.val «end».val RsBytes := fun h => hbrsf (hbrs.mpr h)
        apply WP.spec_bind (ends_with_qnt_exact_spec changed i «end»)
        intro bqnt hbqnt
        split
        · rename_i hbqntt
          have hqnt_i : LineEndsWith changed.val i.val «end».val QntBytes := hbqnt.mp hbqntt
          apply WP.spec_bind (base_name_start_exact_spec changed i «end» hend.1 hend.2.1)
          intro bn hbn
          apply WP.spec_bind (log_contains_exact_spec log changed bn «end»)
          intro bcon hbcon
          split
          · rename_i hbcont
            simp only [WP.spec_ok, true_iff]
            exact ⟨i.val, «end».val, hline_i, Or.inr ⟨hqnt_i, bn.val, hbn, hbcon.mp hbcont⟩⟩
          · rename_i hbconf
            have hnot_i : ¬ ((LineEndsWith changed.val i.val «end».val RsBytes ∧
                LogNamesFile log.val changed.val i.val «end».val) ∨
              (LineEndsWith changed.val i.val «end».val QntBytes ∧
                ∃ b, IsBaseNameStart changed.val i.val «end».val b ∧
                  LogContains log.val changed.val b «end».val)) := by
              rintro (⟨hrs, _⟩ | ⟨_, b', hb', hcon'⟩)
              · exact hnot_rs hrs
              · have hbeq : bn.val = b' := IsBaseNameStart.unique hbn hb'
                rw [← hbeq] at hcon'
                exact hbconf (hbcon.mpr hcon')
            split
            · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              exact hadvance_end hnot_i (by scalar_tac)
            · step as ⟨ i1, hi1 ⟩
              exact hadvance_cont i1 (by scalar_tac) hi1 hnot_i
        · rename_i hbqntf
          have hnot_qnt : ¬ LineEndsWith changed.val i.val «end».val QntBytes := fun h => hbqntf (hbqnt.mpr h)
          have hnot_i : ¬ ((LineEndsWith changed.val i.val «end».val RsBytes ∧
              LogNamesFile log.val changed.val i.val «end».val) ∨
            (LineEndsWith changed.val i.val «end».val QntBytes ∧
              ∃ b, IsBaseNameStart changed.val i.val «end».val b ∧
                LogContains log.val changed.val b «end».val)) := by
            rintro (⟨hrs, _⟩ | ⟨hqnt, _⟩)
            · exact hnot_rs hrs
            · exact hnot_qnt hqnt
          split
          · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            exact hadvance_end hnot_i (by scalar_tac)
          · step as ⟨ i1, hi1 ⟩
            exact hadvance_cont i1 (by scalar_tac) hi1 hnot_i
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨s, e, hline, hmatch⟩
      exact hipre s e hline (Nat.lt_of_lt_of_le hline.1 (by scalar_tac)) hmatch
  · exact ⟨hstart, hpre⟩

/-- `failure_points_at_change` は、失敗ログ `log` と変更ファイル一覧 `changed` について、
`FailurePointsAtChange` と同値な真偽値を返す。 -/
theorem failure_points_at_change_spec (log changed : Slice Std.U8) :
    failure_points_at_change log changed ⦃ b =>
      b = true ↔ FailurePointsAtChange log.val changed.val ⦄ :=
  failure_points_at_change_loop_exact_spec log changed 0#usize
    (fun _ => ⟨Nat.le_refl _, Or.inl rfl⟩)
    (fun _ _ _ hlt => False.elim (Nat.not_lt_zero _ hlt))

end ByteEquivalence

end fraktory_tool_decision.Gate
