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

end fraktory_tool_decision.Gate
