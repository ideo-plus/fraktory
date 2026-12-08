import FraktoryVerification.Quint.Generated.Gate

/-!
`models/tooling/gate.qnt`（モジュール `gate`）の不変条件が、初期状態から何手進んでも成り立つことを示す。
命題は `cargo xtask quint-lean generate` が .qnt から生成した
`FraktoryVerification/Quint/Generated/Gate.lean` の `Gen.<名前>_stmt` で、ここでは名前で指すだけにする。

証明の筋:
- 初期状態がある: `init` の代入どおりの状態を作り、`decide` で確かめる。
- ゲート判断の3つの不変条件（`noTargetIsSkipped`、`failedCheckNeverSucceeds`、`successNeedsEveryCheck`）:
  `Reachable` についての帰納法で示す。`planStderr` はゲート判断の欄を変えず、`runGate` では `stopped` のときは
  `outcome = ""`、そうでないときは `decision` と `checkFailed` / `everyCheckPassed` の純粋な補題に帰着させる。
- 標準エラーの上限（`stderrWithinLimit`）: `Reachable` についての帰納法で示す。`runGate` は `stderr_bytes` を
  変えず、`planStderr` は `HEADER_LENS × LINE_COUNTS × LINE_LENS` の全組み合わせを `decide` で確かめる。
- `gateInvariant`: 4つの不変条件の証明をまとめる。
- `gateInductive`: 各状態変数の値域（`GATES`、`OUTCOME_WORDS`、`REASONS`、`QInt.range 0 STDERR_LIMIT`）と
  `gateInvariant` をまとめる。
-/

namespace Quint.Gate

open Gen

/-- 初期状態で成り立ち、各手で保たれる性質は、到達できるどの状態でも成り立つ。 -/
theorem reachable_induction {P : State → Prop} (init : ∀ σ, Init σ → P σ)
    (step : ∀ σ σ', P σ → Next σ σ' → P σ') : ∀ σ, Reachable σ → P σ := by
  intro σ h
  induction h with
  | init hi => exact init _ hi
  | step _ hn ih => exact step _ _ ih hn

theorem init_exists : Gen.Init_exists_stmt :=
  ⟨⟨false, false, "", false, "", "", 0, Gate.Rust⟩, by decide⟩

/-! ### `decision` についての純粋な補題 -/

private theorem decision_no_target (g : Gate) (o : Observed) (h : g ≠ Gate.Rust) :
    outcomeName (decision g false o).1 = if g = Gate.Red then "RETRY" else "SKIPPED" := by
  cases g with
  | Rust => exact False.elim (h rfl)
  | Red => rfl
  | Quint => rfl
  | QntMutants => rfl
  | Lean => rfl
  | Mutants => rfl

private theorem decision_failed_never_succeeds (g : Gate) (targets : Bool) (o : Observed)
    (hfail : checkFailed g targets o) :
    ¬(outcomeName (decision g targets o).1 = "SUCCESS" ∨
      outcomeName (decision g targets o).1 = "PARTIAL_SUCCESS") := by
  cases g with
  | Red =>
    cases targets
    · unfold checkFailed at hfail; dsimp only at hfail; rw [decide_eq_true_eq] at hfail; exact absurd hfail.1 (by decide)
    · cases hrt : o.red_tests <;> cases hfp : o.failure_points_at_change
      · unfold decision outcomeName; dsimp only; rw [hrt, hfp]; decide
      · unfold checkFailed at hfail; dsimp only at hfail; rw [hrt, hfp] at hfail; exact absurd hfail (by decide)
      · unfold decision outcomeName; dsimp only; rw [hrt, hfp]; decide
      · unfold decision outcomeName; dsimp only; rw [hrt, hfp]; decide
  | Rust =>
    cases hfmt : o.fmt <;> cases hclippy : o.clippy <;> cases htests : o.tests
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold decision outcomeName; dsimp only; rw [hfmt, hclippy, htests]; decide
    · unfold checkFailed at hfail; dsimp only at hfail; rw [hfmt, hclippy, htests] at hfail; exact absurd hfail (by decide)
  | Quint =>
    cases targets
    · unfold checkFailed at hfail; dsimp only at hfail; rw [decide_eq_true_eq] at hfail; exact absurd hfail.1 (by decide)
    · cases hvm : o.verify_model <;> cases htm : o.test_model
      · unfold decision outcomeName; dsimp only; rw [hvm, htm]; decide
      · unfold decision outcomeName; dsimp only; rw [hvm, htm]; decide
      · unfold decision outcomeName; dsimp only; rw [hvm, htm]; decide
      · unfold checkFailed at hfail; dsimp only at hfail; rw [hvm, htm] at hfail; exact absurd hfail (by decide)
  | QntMutants =>
    cases targets
    · unfold checkFailed at hfail; dsimp only at hfail; rw [decide_eq_true_eq] at hfail; exact absurd hfail.1 (by decide)
    · cases hmt : o.mutate_model_task <;> cases hmm : o.mutate_model
      · unfold decision outcomeName; dsimp only; rw [hmt, hmm]; decide
      · unfold decision outcomeName; dsimp only; rw [hmt, hmm]; decide
      · unfold decision outcomeName; dsimp only; rw [hmt, hmm]; decide
      · unfold checkFailed at hfail; dsimp only at hfail; rw [hmt, hmm] at hfail; exact absurd hfail (by decide)
  | Lean =>
    cases targets
    · unfold checkFailed at hfail; dsimp only at hfail; rw [decide_eq_true_eq] at hfail; exact absurd hfail.1 (by decide)
    · cases hvl : o.verify_lean
      · unfold decision outcomeName; dsimp only; rw [hvl]; decide
      · unfold checkFailed at hfail; dsimp only at hfail; rw [hvl] at hfail; exact absurd hfail (by decide)
  | Mutants =>
    cases targets
    · unfold checkFailed at hfail; dsimp only at hfail; rw [decide_eq_true_eq] at hfail; exact absurd hfail.1 (by decide)
    · unfold checkFailed at hfail
      dsimp only at hfail
      rw [decide_eq_true_eq] at hfail
      obtain ⟨-, hcond⟩ := hfail
      unfold decision
      dsimp only
      split
      · decide
      · split
        · decide
        · rename_i hnot3m
          split
          · rename_i hzero
            rcases hcond with ⟨h0, _⟩ | ⟨h3, hmissed⟩
            · exact absurd hzero h0
            · exact absurd ⟨h3, hmissed⟩ hnot3m
          · split
            · rename_i hthree
              rcases hcond with ⟨_, h3⟩ | ⟨h3, hmissed⟩
              · exact absurd hthree h3
              · exact absurd ⟨h3, hmissed⟩ hnot3m
            · split
              · decide
              · split <;> decide

private theorem outcomeName_eq_success {o : Outcome} (h : outcomeName o = "SUCCESS") :
    o = Outcome.Success := by
  cases o with
  | Success => rfl
  | PartialSuccess => exact absurd h (by decide)
  | Retry => exact absurd h (by decide)
  | Fail => exact absurd h (by decide)
  | Skipped => exact absurd h (by decide)

private theorem decision_success_needs_every_check (g : Gate) (targets : Bool) (o : Observed)
    (hsuc : outcomeName (decision g targets o).1 = "SUCCESS") :
    everyCheckPassed g targets o := by
  have hsuc : (decision g targets o).1 = Outcome.Success := outcomeName_eq_success hsuc
  cases g with
  | Red =>
    cases targets
    · unfold decision at hsuc; dsimp only at hsuc; split at hsuc
      · exact absurd hsuc (by decide)
      · rename_i h; exact absurd (by decide) h
    · cases hrt : o.red_tests <;> cases hfp : o.failure_points_at_change
      · unfold decision at hsuc; dsimp only at hsuc; rw [hrt, hfp] at hsuc; exact absurd hsuc (by decide)
      · unfold everyCheckPassed; dsimp only; rw [hrt, hfp]; decide
      · unfold decision at hsuc; dsimp only at hsuc; rw [hrt, hfp] at hsuc; exact absurd hsuc (by decide)
      · unfold decision at hsuc; dsimp only at hsuc; rw [hrt, hfp] at hsuc; exact absurd hsuc (by decide)
  | Rust =>
    cases hfmt : o.fmt <;> cases hclippy : o.clippy <;> cases htests : o.tests
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold decision at hsuc; dsimp only at hsuc; rw [hfmt, hclippy, htests] at hsuc; exact absurd hsuc (by decide)
    · unfold everyCheckPassed; dsimp only; rw [hfmt, hclippy, htests]; decide
  | Quint =>
    cases targets
    · unfold decision at hsuc; dsimp only at hsuc; split at hsuc
      · exact absurd hsuc (by decide)
      · rename_i h; exact absurd (by decide) h
    · cases hvm : o.verify_model <;> cases htm : o.test_model
      · unfold decision at hsuc; dsimp only at hsuc; rw [hvm, htm] at hsuc; exact absurd hsuc (by decide)
      · unfold decision at hsuc; dsimp only at hsuc; rw [hvm, htm] at hsuc; exact absurd hsuc (by decide)
      · unfold decision at hsuc; dsimp only at hsuc; rw [hvm, htm] at hsuc; exact absurd hsuc (by decide)
      · unfold everyCheckPassed; dsimp only; rw [hvm, htm]; decide
  | QntMutants =>
    cases targets
    · unfold decision at hsuc; dsimp only at hsuc; split at hsuc
      · exact absurd hsuc (by decide)
      · rename_i h; exact absurd (by decide) h
    · cases hmt : o.mutate_model_task <;> cases hmm : o.mutate_model
      · unfold decision at hsuc; dsimp only at hsuc; rw [hmt, hmm] at hsuc; exact absurd hsuc (by decide)
      · unfold decision at hsuc; dsimp only at hsuc; rw [hmt, hmm] at hsuc; exact absurd hsuc (by decide)
      · unfold decision at hsuc; dsimp only at hsuc; rw [hmt, hmm] at hsuc; exact absurd hsuc (by decide)
      · unfold everyCheckPassed; dsimp only; rw [hmt, hmm]; decide
  | Lean =>
    cases targets
    · unfold decision at hsuc; dsimp only at hsuc; split at hsuc
      · exact absurd hsuc (by decide)
      · rename_i h; exact absurd (by decide) h
    · cases hvl : o.verify_lean
      · unfold decision at hsuc; dsimp only at hsuc; rw [hvl] at hsuc; exact absurd hsuc (by decide)
      · unfold everyCheckPassed; dsimp only; rw [hvl]; decide
  | Mutants =>
    cases targets
    · unfold decision at hsuc; dsimp only at hsuc; split at hsuc
      · exact absurd hsuc (by decide)
      · rename_i h; exact absurd (by decide) h
    · unfold decision at hsuc
      dsimp only at hsuc
      split at hsuc
      · exact absurd hsuc (by decide)
      · split at hsuc
        · exact absurd hsuc (by decide)
        · split at hsuc
          · rename_i hzero
            unfold everyCheckPassed; dsimp only; rw [decide_eq_true_eq]; exact ⟨rfl, hzero⟩
          · split at hsuc
            · exact absurd hsuc (by decide)
            · split at hsuc
              · exact absurd hsuc (by decide)
              · split at hsuc
                · exact absurd hsuc (by decide)
                · exact absurd hsuc (by decide)

private theorem decision_reason_in_reasons (g : Gate) (targets : Bool) (o : Observed) :
    (decision g targets o).2 ∈ REASONS := by
  cases g with
  | Red =>
    cases targets
    · unfold decision; dsimp only; split
      · decide
      · rename_i h; exact absurd (by decide) h
    · cases hrt : o.red_tests <;> cases hfp : o.failure_points_at_change <;>
        (unfold decision; dsimp only; rw [hrt, hfp]; decide)
  | Rust =>
    cases hfmt : o.fmt <;> cases hclippy : o.clippy <;> cases htests : o.tests <;>
      (unfold decision; dsimp only; rw [hfmt, hclippy, htests]; decide)
  | Quint =>
    cases targets
    · unfold decision; dsimp only; split
      · decide
      · rename_i h; exact absurd (by decide) h
    · cases hvm : o.verify_model <;> cases htm : o.test_model <;>
        (unfold decision; dsimp only; rw [hvm, htm]; decide)
  | QntMutants =>
    cases targets
    · unfold decision; dsimp only; split
      · decide
      · rename_i h; exact absurd (by decide) h
    · cases hmt : o.mutate_model_task <;> cases hmm : o.mutate_model <;>
        (unfold decision; dsimp only; rw [hmt, hmm]; decide)
  | Lean =>
    cases targets
    · unfold decision; dsimp only; split
      · decide
      · rename_i h; exact absurd (by decide) h
    · cases hvl : o.verify_lean <;> (unfold decision; dsimp only; rw [hvl]; decide)
  | Mutants =>
    cases targets
    · unfold decision; dsimp only; split
      · decide
      · rename_i h; exact absurd (by decide) h
    · unfold decision
      dsimp only
      split
      · decide
      · split
        · decide
        · split
          · decide
          · split
            · decide
            · split
              · decide
              · split <;> decide

private theorem outcomeName_in_words (o : Outcome) : outcomeName o ∈ OUTCOME_WORDS := by
  cases o <;> decide

/-! ### 4つの不変条件 -/

theorem noTargetIsSkipped_holds : Gen.noTargetIsSkipped_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, hname, -⟩ := h
    unfold noTargetIsSkipped
    intro ⟨⟨⟨hne, _⟩, _⟩, _⟩
    exact absurd hname hne
  · intro σ σ' ih h
    unfold noTargetIsSkipped at ih ⊢
    rcases h with h | h
    · obtain ⟨-, _, -, -, g, -, hlast, _, -, _, -, -, -, htarget,
        _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, hbody⟩ := h
      dsimp only at htarget hbody
      obtain ⟨-, -, hout, -⟩ := hbody
      intro ⟨⟨⟨_, hnotrust⟩, hnotarget⟩, hne⟩
      rw [hlast] at hnotrust ⊢
      rw [htarget] at hnotarget
      rw [hout] at hne ⊢
      split at hne
      · exact False.elim (hne rfl)
      · rename_i hnotstopped
        split
        · rename_i hstopped; exact False.elim (hnotstopped hstopped)
        · have hf : decide (hasTarget g _ _) = false := Bool.eq_false_iff.mpr hnotarget
          rw [hf]
          exact decision_no_target g _ hnotrust
    · obtain ⟨hlast, -, -, hname, htarget, hout, -⟩ := h
      rw [hlast, hname, htarget, hout]
      exact ih

theorem failedCheckNeverSucceeds_holds : Gen.failedCheckNeverSucceeds_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, hname, -⟩ := h
    unfold failedCheckNeverSucceeds
    intro ⟨hne, _⟩
    exact absurd hname hne
  · intro σ σ' ih h
    unfold failedCheckNeverSucceeds at ih ⊢
    rcases h with h | h
    · obtain ⟨-, _, -, -, g, -, -, _, -, _, -, -, -, -,
        _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, hbody⟩ := h
      dsimp only at hbody
      obtain ⟨hcf, -, hout, -⟩ := hbody
      intro ⟨_, hfailed⟩
      rw [hcf, decide_eq_true_eq] at hfailed
      rw [hout]
      split
      · decide
      · exact decision_failed_never_succeeds g _ _ hfailed
    · obtain ⟨-, hcf, -, hname, -, hout, -⟩ := h
      rw [hcf, hname, hout]
      exact ih

theorem successNeedsEveryCheck_holds : Gen.successNeedsEveryCheck_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, hout, -⟩ := h
    unfold successNeedsEveryCheck
    intro hsuc
    rw [hout] at hsuc
    exact absurd hsuc (by decide)
  · intro σ σ' ih h
    unfold successNeedsEveryCheck at ih ⊢
    rcases h with h | h
    · obtain ⟨-, _, -, -, g, -, -, _, -, _, -, -, -, -,
        _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, hbody⟩ := h
      dsimp only at hbody
      obtain ⟨-, hecp, hout, -⟩ := hbody
      intro hsuc
      rw [hout] at hsuc
      rw [hecp, decide_eq_true_eq]
      split at hsuc
      · exact absurd hsuc (by decide)
      · exact decision_success_needs_every_check g _ _ hsuc
    · obtain ⟨-, -, hecp, -, -, hout, -⟩ := h
      rw [hecp, hout]
      exact ih

private theorem stderr_samples_within_limit :
    ∀ h ∈ HEADER_LENS, ∀ c ∈ LINE_COUNTS, ∀ l ∈ LINE_LENS,
      ((3 : Int) * stderrBytes h c l) + LONGEST_WORD ≤ TAKT_OUTPUT_LIMIT := by
  decide

theorem stderrWithinLimit_holds : Gen.stderrWithinLimit_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, -, -, hbytes⟩ := h
    unfold stderrWithinLimit
    rw [hbytes]
    decide
  · intro σ σ' ih h
    unfold stderrWithinLimit at ih ⊢
    rcases h with h | h
    · rw [h.1]
      exact ih
    · obtain ⟨-, -, -, -, -, -, -, -, hl, hhl, lc, hlc, ll, hll, hbytes⟩ := h
      rw [hbytes]
      exact stderr_samples_within_limit hl hhl lc hlc ll hll

/-! ### 全体と帰納的不変条件 -/

theorem gateInvariant_holds : Gen.gateInvariant_stmt := by
  intro σ h
  exact ⟨noTargetIsSkipped_holds σ h, failedCheckNeverSucceeds_holds σ h,
    successNeedsEveryCheck_holds σ h, stderrWithinLimit_holds σ h⟩

private theorem stderr_samples_in_range :
    ∀ h ∈ HEADER_LENS, ∀ c ∈ LINE_COUNTS, ∀ l ∈ LINE_LENS,
      stderrBytes h c l ∈ QInt.range (0 : Int) STDERR_LIMIT := by
  decide

private theorem gate_name_reachable :
    ∀ σ, Reachable σ → σ.gate_name ∈ (Finset.image (fun ξ => gateName ξ) GATES) ∪ ({""} : Finset String) := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, hname, -⟩ := h
    rw [hname]
    decide
  · intro σ σ' ih h
    rcases h with h | h
    · obtain ⟨-, gt, hgt, hname, -⟩ := h
      rw [hname]
      exact Finset.mem_union_left _ hgt
    · obtain ⟨-, -, -, hname, -⟩ := h
      rw [hname]
      exact ih

private theorem outcome_reachable :
    ∀ σ, Reachable σ → σ.outcome ∈ OUTCOME_WORDS := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, hout, -⟩ := h
    rw [hout]
    decide
  · intro σ σ' ih h
    rcases h with h | h
    · obtain ⟨-, _, -, -, _, -, -, _, -, _, -, -, -, -,
        _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, hbody⟩ := h
      dsimp only at hbody
      obtain ⟨-, -, hout, -⟩ := hbody
      rw [hout]
      split
      · decide
      · exact outcomeName_in_words _
    · obtain ⟨-, -, -, -, -, hout, -⟩ := h
      rw [hout]
      exact ih

private theorem reason_reachable :
    ∀ σ, Reachable σ → σ.reason ∈ REASONS := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, -, hreason, -⟩ := h
    rw [hreason]
    decide
  · intro σ σ' ih h
    rcases h with h | h
    · obtain ⟨-, _, -, -, g, -, -, _, -, _, -, -, -, -,
        _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, _, -, hbody⟩ := h
      dsimp only at hbody
      obtain ⟨-, -, -, hreason⟩ := hbody
      rw [hreason]
      split
      · decide
      · exact decision_reason_in_reasons g _ _
    · obtain ⟨-, -, -, -, -, -, hreason, -⟩ := h
      rw [hreason]
      exact ih

private theorem stderr_bytes_reachable :
    ∀ σ, Reachable σ → σ.stderr_bytes ∈ QInt.range (0 : Int) STDERR_LIMIT := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, -, -, hbytes⟩ := h
    rw [hbytes]
    decide
  · intro σ σ' ih h
    rcases h with h | h
    · rw [h.1]
      exact ih
    · obtain ⟨-, -, -, -, -, -, -, -, hl, hhl, lc, hlc, ll, hll, hbytes⟩ := h
      rw [hbytes]
      exact stderr_samples_in_range hl hhl lc hlc ll hll

theorem gateInductive_holds : Gen.gateInductive_stmt := by
  intro σ h
  refine ⟨?_, gate_name_reachable σ h, ?_, ?_, ?_,
    outcome_reachable σ h, reason_reachable σ h, stderr_bytes_reachable σ h, gateInvariant_holds σ h⟩
  · cases σ.last_gate <;> decide
  · cases σ.has_target <;> decide
  · cases σ.check_failed <;> decide
  · cases σ.every_check_passed <;> decide

end Quint.Gate
