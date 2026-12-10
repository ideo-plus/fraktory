import FraktoryVerification.Quint.Generated.ValueRules

/-!
`models/attractor/value_rules.qnt`（モジュール `value_rules`）の不変条件が、初期状態から何手進んでも
成り立つことを示す。命題は `cargo xtask quint-lean generate` が .qnt から生成した
`FraktoryVerification/Quint/Generated/ValueRules.lean` の `Gen.<名前>_stmt` で、ここでは名前で指すだけにする。

証明の筋:
- 初期状態がある: `init` の代入どおりの状態を作り、`decide` で確かめる。
- 状態を読まない不変条件（`shapeMappingIsBijective`、`namesAreDistinct`、`timeUnitsAreConsistent`、
  `edgeOrderIsTotal`、`edgeOrderIsAscending`）: どの状態でも同じ値なので、定義を開き、有限の集合と表の計算を
  `decide` で確かめる。
- 状態を読む不変条件（`terminalHandlersComeFromTerminalShapes`、`totalAttemptsIncludeFirstRun`、
  `totalAttemptsAtMostTwoPow32`、`timeoutMillisFitInU64`、`nodeTypeOverridesShape`）: `Reachable` についての帰納法で示す。初期状態では
  `init` の代入から、各手では action ごとに、その action が書いた欄は代入した値から、書かない欄は帰納法の仮定から
  示す。書いた値は、nondet で選んだ表の鍵ごとに決まるので、鍵についての `∀ k ∈ 鍵の集合` に直して `decide` で
  確かめる。
- どの不変条件も、そのままで帰納的だった（強めた不変条件は要らなかった）。
- `valueRulesInvariant`: 構成要素の証明をまとめる。
-/

namespace Quint.ValueRules

open Gen

/-- 初期状態で成り立ち、各手で保たれる性質は、到達できるどの状態でも成り立つ。 -/
theorem reachable_induction {P : State → Prop} (init : ∀ σ, Init σ → P σ)
    (step : ∀ σ σ', P σ → Next σ σ' → P σ') : ∀ σ, Reachable σ → P σ := by
  intro σ h
  induction h with
  | init hi => exact init _ hi
  | step _ hn ih => exact step _ _ ih hn

theorem init_exists : Gen.Init_exists_stmt :=
  ⟨⟨"", "", -1, 0, 0, "", "", ""⟩, by decide⟩

/-! ### 状態を読まない不変条件 -/

theorem shapeMappingIsBijective_holds : Gen.shapeMappingIsBijective_stmt := by
  intro σ _
  unfold shapeMappingIsBijective
  decide

theorem namesAreDistinct_holds : Gen.namesAreDistinct_stmt := by
  intro σ _
  unfold namesAreDistinct
  decide

-- [lean->req~attractor-timeout-millis~1]
theorem timeUnitsAreConsistent_holds : Gen.timeUnitsAreConsistent_stmt := by
  intro σ _
  unfold timeUnitsAreConsistent
  decide

-- [lean->req~attractor-edge-weight-order~1]
theorem edgeOrderIsTotal_holds : Gen.edgeOrderIsTotal_stmt := by
  intro σ _
  refine ⟨?_, ?_⟩
  · unfold edgeOrderIsTotal_defined
    decide
  · unfold edgeOrderIsTotal
    decide

-- [lean->req~attractor-edge-weight-order~1]
theorem edgeOrderIsAscending_holds : Gen.edgeOrderIsAscending_stmt := by
  intro σ _
  unfold edgeOrderIsAscending
  decide

/-! ### 状態を読む不変条件 -/

theorem terminalHandlersComeFromTerminalShapes_holds : Gen.terminalHandlersComeFromTerminalShapes_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨hs, hh, -⟩ := h
    unfold terminalHandlersComeFromTerminalShapes
    rw [hs, hh]
    decide
  · intro σ σ' ih h
    unfold terminalHandlersComeFromTerminalShapes at ih ⊢
    rcases h with h | h | h | h | h
    · -- resolveShape: 綴りと handler を同じ Shape から書く。
      obtain ⟨-, -, -, -, -, -, name, -, hshape, s, hs, hhandler⟩ := h
      rw [Finset.mem_filter] at hs
      rw [hshape, hhandler, ← hs.2]
      cases s <;> decide
    · -- resolveMaxRetries は綴りと handler を書かない。
      obtain ⟨hshape, hhandler, -⟩ := h
      rw [hshape, hhandler]
      exact ih
    · -- resolveTimeout は綴りと handler を書かない。
      obtain ⟨hshape, hhandler, -⟩ := h
      rw [hshape, hhandler]
      exact ih
    · -- compareEdgeWeights は綴りと handler を書かない。
      obtain ⟨hshape, hhandler, -⟩ := h
      rw [hshape, hhandler]
      exact ih
    · -- resolveNodeHandler は綴りと handler を書かない。
      obtain ⟨hshape, hhandler, -⟩ := h
      rw [hshape, hhandler]
      exact ih

-- 総実行回数を書くのは resolveMaxRetries だけで、書く値は表の値 + 1。
theorem total_attempts_step {P : Int → Prop}
    (hsample : ∀ k ∈ QMap.keys MAX_RETRIES_SAMPLES, P (totalAttempts (QMap.get MAX_RETRIES_SAMPLES k)))
    (σ σ' : State) (ih : P σ.total_attempts) (h : Next σ σ') : P σ'.total_attempts := by
  rcases h with h | h | h | h | h
  · obtain ⟨htotal, -⟩ := h
    rw [htotal]
    exact ih
  · obtain ⟨-, -, -, -, -, -, -, k, hk, -, htotal⟩ := h
    rw [htotal]
    exact hsample k hk
  · obtain ⟨-, -, htotal, -⟩ := h
    rw [htotal]
    exact ih
  · obtain ⟨-, -, htotal, -⟩ := h
    rw [htotal]
    exact ih
  · obtain ⟨-, -, htotal, -⟩ := h
    rw [htotal]
    exact ih

-- [lean->req~attractor-max-retries-total-attempts~1]
theorem totalAttemptsIncludeFirstRun_holds : Gen.totalAttemptsIncludeFirstRun_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, htotal, -⟩ := h
    unfold totalAttemptsIncludeFirstRun
    rw [htotal]
    decide
  · intro σ σ' ih h
    exact total_attempts_step (P := fun n => n = -1 ∨ n ≥ 1) (by decide) σ σ' ih h

-- [lean->req~attractor-max-retries-total-attempts~1]
theorem totalAttemptsAtMostTwoPow32_holds : Gen.totalAttemptsAtMostTwoPow32_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, htotal, -⟩ := h
    unfold totalAttemptsAtMostTwoPow32
    rw [htotal]
    decide
  · intro σ σ' ih h
    exact total_attempts_step (P := fun n => n ≤ WORD) (by decide) σ σ' ih h

-- [lean->req~attractor-timeout-overflow~1]
theorem timeoutMillisFitInU64_holds : Gen.timeoutMillisFitInU64_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, hlow, hhigh, -⟩ := h
    unfold timeoutMillisFitInU64
    rw [hlow, hhigh]
    decide
  · intro σ σ' ih h
    unfold timeoutMillisFitInU64 at ih ⊢
    rcases h with h | h | h | h | h
    · obtain ⟨-, hlow, hhigh, -⟩ := h
      rw [hlow, hhigh]
      exact ih
    · obtain ⟨-, -, hlow, hhigh, -⟩ := h
      rw [hlow, hhigh]
      exact ih
    · -- resolveTimeout: 選んだ鍵の量と単位から計算したミリ秒か、収まらなければ -1 と -1 を書く。
      obtain ⟨-, -, -, -, -, -, k, hk, -, h⟩ := h
      dsimp only at h
      obtain ⟨-, h⟩ := h
      rcases h with ⟨hfits, hlow, hhigh⟩ | ⟨-, hlow, hhigh⟩
      · rw [hlow, hhigh]
        clear hlow hhigh
        revert hfits
        revert hk
        revert k
        decide
      · rw [hlow, hhigh]
        decide
    · obtain ⟨-, -, -, hlow, hhigh, -⟩ := h
      rw [hlow, hhigh]
      exact ih
    · obtain ⟨-, -, -, hlow, hhigh, -⟩ := h
      rw [hlow, hhigh]
      exact ih

-- [lean->req~attractor-dot-type-overrides-shape~1]
theorem nodeTypeOverridesShape_holds : Gen.nodeTypeOverridesShape_stmt := by
  apply reachable_induction
  · intro σ h
    obtain ⟨-, -, -, -, -, -, htype, hresolved⟩ := h
    unfold nodeTypeOverridesShape
    rw [htype, hresolved]
    decide
  · intro σ σ' ih h
    unfold nodeTypeOverridesShape at ih ⊢
    refine ⟨ih.1, ?_⟩
    rcases h with h | h | h | h | h
    · obtain ⟨-, -, -, -, htype, hresolved, -⟩ := h
      rw [htype, hresolved]
      exact ih.2
    · obtain ⟨-, -, -, -, -, htype, hresolved, -⟩ := h
      rw [htype, hresolved]
      exact ih.2
    · obtain ⟨-, -, -, -, htype, hresolved, -⟩ := h
      rw [htype, hresolved]
      exact ih.2
    · obtain ⟨-, -, -, -, -, htype, hresolved, -⟩ := h
      rw [htype, hresolved]
      exact ih.2
    · -- resolveNodeHandler: type が非空なら type そのもの、空なら shape 由来組み込み handler を書く。
      obtain ⟨-, -, -, -, -, -, type_text, -, htype, shape_name, -, -, hresolved⟩ := h
      rw [htype, hresolved]
      unfold resolveNodeHandlerName
      by_cases hne : type_text ≠ ""
      · simp [hne]
      · have hempty : type_text = "" := Classical.not_not.mp hne
        subst hempty
        refine ⟨fun hcontra => False.elim (hcontra rfl), fun _ => ?_⟩
        simp only [ne_eq, not_true_eq_false, ↓reduceIte]
        cases QMap.get NODE_SHAPE_SAMPLES shape_name <;> decide

/-! ### 全体 -/

theorem valueRulesInvariant_holds : Gen.valueRulesInvariant_stmt := by
  intro σ h
  have total := edgeOrderIsTotal_holds σ h
  refine ⟨fun _ => total.1, ?_⟩
  exact ⟨shapeMappingIsBijective_holds σ h, namesAreDistinct_holds σ h,
    terminalHandlersComeFromTerminalShapes_holds σ h, totalAttemptsIncludeFirstRun_holds σ h,
    totalAttemptsAtMostTwoPow32_holds σ h, timeUnitsAreConsistent_holds σ h, timeoutMillisFitInU64_holds σ h,
    total.2, edgeOrderIsAscending_holds σ h, nodeTypeOverridesShape_holds σ h⟩

end Quint.ValueRules
