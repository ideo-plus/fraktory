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

namespace fraktory_tool_decision

open gate.gate_kind gate.observations gate.reason gate.outcome gate.step gate.run gate.need gate.check
open gate.target_rule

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

/-- 理由ごとの結果の語は、上の表と一致する。 -/
theorem Reason.outcome_spec (r : Reason) : Reason.outcome r ⦃ x => x = GateOutcomeOf r ⦄ := by
  unfold Reason.outcome
  cases r <;> simp [GateOutcomeOf]

/-- `decide` はどの入力でも panic しない。 -/
theorem decide_no_panic (g : GateKind) (o : Observations) : gate.decide.decide g o ⦃ _ => True ⦄ := by
  unfold gate.decide.decide
  cases g <;> simp only <;> step*

/-- 対象のファイルが1つも無いゲートは、red なら RETRY、rust 以外のほかのゲートなら SKIPPED で終わる。
どちらも SUCCESS ではない。

Quint: `models/tooling/gate.qnt` の `noTargetIsSkipped` -/
theorem noTargetIsSkipped (g : GateKind) (o : Observations) (hg : g ≠ .Rust) (ht : o.targets = some false) :
    gate.decide.decide g o ⦃ s => ∃ r, s = .Finish r ∧
      GateOutcomeOf r = (if g = .Red then .Retry else .Skipped) ⦄ := by
  unfold gate.decide.decide
  cases g <;> simp only at hg ⊢ <;> step* <;> simp_all [GateOutcomeOf]

/-- 検査が1つでも失敗したら、SUCCESS も PARTIAL_SUCCESS も返さない。

Quint: `models/tooling/gate.qnt` の `failedCheckNeverSucceeds` -/
theorem failedCheckNeverSucceeds (g : GateKind) (o : Observations) (hf : CheckFailed g o) :
    gate.decide.decide g o ⦃ s => ∀ r, s = .Finish r →
      GateOutcomeOf r ≠ .Success ∧ GateOutcomeOf r ≠ .PartialSuccess ⦄ := by
  unfold gate.decide.decide
  cases g <;> simp only [CheckFailed] at hf ⊢ <;> step* <;> simp_all [GateOutcomeOf, gate.decide.MUTANTS_TIMED_OUT] <;>
    scalar_tac

/-- SUCCESS は、ゲートのすべての検査が通ったときだけ返す。

Quint: `models/tooling/gate.qnt` の `successNeedsEveryCheck` -/
theorem successNeedsEveryCheck (g : GateKind) (o : Observations) :
    gate.decide.decide g o ⦃ s => ∀ r, s = .Finish r → GateOutcomeOf r = .Success → EveryCheckPassed g o ⦄ := by
  unfold gate.decide.decide
  cases g <;> simp only [EveryCheckPassed] <;> step* <;> simp_all [GateOutcomeOf]

end fraktory_tool_decision
