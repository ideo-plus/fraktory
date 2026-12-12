import FraktoryVerification.Generated.FraktoryToolDecision
import FraktoryVerification.Tooling.Gate
import FraktoryVerification.Tooling.MutateModel
open Aeneas Aeneas.Std Result

/-!
GitHub Actions の workflow の判断（`fraktory_tool_decision::workflow`）の証明。

翻訳元の Quint のモデルは `models/tooling/workflow.qnt`（トリガ・RTR）、`models/tooling/workflow_ops.qnt`（マージキュー・スイープ・ignored・日次）、`models/tooling/workflow_ci.qnt`（checkout・Lean 変更判定・Wave 6 CI 検査）、`models/tooling/workflow_gate_veil.qnt`（Gate・Veil 変更判定・CI ジョブ選択）の 4 分割モデルで、定理の名前はその不変条件の名前に合わせる。各定理の
`Quint:` の行が、対応する `.qnt` ファイルと不変条件を指す。

| Quint の不変条件 | 定理 |
| --- | --- |
| `unsubscribedNeverRuns` | `unsubscribedNeverRuns` |
| `subscribedNeedsFilters`、`listedWithoutFiltersSubscribes` | `subscribedNeedsFilters` |
| `evaluatedNeedsTruthyEntry`、`skippedNeedsNoTruthyEntry`、`subscribedValidRuns` | `evaluatedNeedsTruthyEntry` |
| `operatorsKeepTheirMeaning` | `notIsBool`、`andKeepsAnOperand`、`orKeepsAnOperand`、`equalIsSame`、`notEqualIsNotSame` |
| `undefinedIsNotNull` | `undefinedIsNotNull` |
| `testMergeNeedsBaseThenHead`、`matchingTestMergePasses` | `testMergeNeedsBaseAndHead`、`baseMatchesRequiresExactOrFirstParentChain`（base と head が空でないことと、第 1 親の直接一致または第 1 親連鎖一致の双方向 `iff` まで。親の行の読み方は MBT・proptest・`xtask/tests/ci.rs` で確かめる） |
| `groupHeadNeedsSameCommit` | `groupHeadNeedsSameCommit` |
| `groupFirstParentNeedsBaseInChain` | `groupFirstParentNeedsBaseInChain` |
| `leanNoBaseRuns`、`leanOtherEventsRun` | `leanNoBaseRuns` |
| `leanSkipNeedsNoRelevantChange` | `leanSkipNeedsNoRelevantChange` |
| `leanUnchangedSkips` | `leanUnchangedSkips` |
| `veilNoBaseRuns` | `veilNoBaseRuns` |
| `veilOtherEventsRun` | `veilOtherEventsRun` |
| `veilSkipNeedsNoRelevantChange` | `veilSkipNeedsNoRelevantChange` |
| `veilUnchangedSkips` | `veilUnchangedSkips` |
| `gatePassesOnlyWhenAllSucceed` | `gatePassesOnlyWhenAllSucceed` |
| `queueNumberNeedsQueueRef` | `queueNumberNeedsQueueRef`（番号が空でなく、ref の中にあることまで。形は証明しない） |
| `statusSuccessOnlyOnSuccess` | `statusSuccessOnlyOnSuccess` |
| `sweepNeverCancelsLiveOrUnknownBranch`、`sweepNeverCancelsOwnRunOrBranch`、`sweepCancelsOnlyStaleMergeGroup`、`sweepStaleMergeGroupCancels` | `sweepCancelsOnlyStaleMergeGroup`、`sweepNeverCancelsLiveOrUnknownBranch`、`sweepNeverCancelsOwnRunOrBranch`、`sweepStaleMergeGroupCancels` |
| `commentsNeverRun` ほか Review Thread Resolution の購読の決まり | 証明しない（本物の workflow を読むのは xtask なので、`cargo xtask workflow-triggers` がイベントの全組で確かめる） |

Quint には panic が無いので、「どの入力でも panic しない」は Lean だけで示す（`*_no_panic` と各 `*_spec`）。
`evaluate` のループが各節に `value_of` の値を順に入れることと、正しい並びで `some` を返すことは、MBT
（`trigger_values` を照合する）と proptest で確かめ、ここでは panic しないことだけを示す。
親の行の読み方（`test_merge` の awk と同じ読み方）と ref の形は、前の bash との照合
（`xtask/tests/ci.rs`）と proptest で確かめる。

モデルの側の定義（`Truthy`、`At`、`Admits` など）は、Rust の関数を参照せずに `workflow.qnt` を写してここに
直接書く。Rust の側を壊すと証明が落ちるようにするためである。
-/

namespace fraktory_tool_decision.Workflow

open workflow.bytes workflow.required workflow.checkout workflow.queue_ref
open workflow.trigger.value workflow.trigger.node workflow.trigger.outcome workflow.trigger.evaluate
open workflow.trigger.subscribed

/-! ### バイト列の比べ方

非形式の筋: `equal` は長さが違えば `false`、同じなら添字の小さい方から1つずつ比べ、違えば `false`、最後まで
同じなら `true` を返す。ループの不変条件は「`index` より前が等しい」。 -/

theorem equal_loop_spec (left right : Slice Std.U8) (index : Std.Usize) (hlen : left.length = right.length)
    (h : index.val ≤ left.length) (hpre : left.val.take index.val = right.val.take index.val) :
    equal_loop left right index ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold equal_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => left.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ left.length ∧ left.val.take i.val = right.val.take i.val)
  · rintro i ⟨hi, hipre⟩
    unfold equal_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      step as ⟨ y, hy ⟩
      split
      · rename_i hxy
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hlr
        have heq : x = y := by simp only [hx, hy, hlr]
        simp [heq] at hxy
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi' ⟩
        have hti : left.val.take i'.val = right.val.take i'.val := by
          rw [hi', MutateModel.take_succ_of_lt _ _ (by scalar_tac), MutateModel.take_succ_of_lt _ _ (by scalar_tac),
            hipre, ← hx, ← hy, hxy']
        refine ⟨by scalar_tac, hti, by scalar_tac⟩
    · rename_i hge
      have hil : i.val = left.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      have e := hipre
      rw [hil, List.take_of_length_le (le_of_eq rfl), hlen, List.take_of_length_le (le_of_eq rfl)] at e
      exact e
  · exact ⟨h, hpre⟩

/-- `equal` は panic せず、2つのバイト列が等しいときだけ `true` を返す。 -/
@[step]
theorem equal_spec (left right : Slice Std.U8) :
    equal left right ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold equal
  dsimp only
  split
  · rename_i hne
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro heq
    have hlen : left.len = right.len := by simp [Slice.len, heq]
    simp [hlen] at hne
  · rename_i heq
    simp only [bne_iff_ne, ne_eq, not_not] at heq
    have hlen : left.length = right.length := by simpa using congrArg UScalar.val heq
    exact equal_loop_spec left right 0#usize hlen (by simp) (by simp)

/-! ### Fraktory CI Gate と Check unresolved comments -/

/-- `success` の7バイト（ASCII）。Rust の定数を参照せずに書く。 -/
def SuccessBytes : List Std.U8 := [115#u8, 117#u8, 99#u8, 99#u8, 101#u8, 115#u8, 115#u8]

theorem success_bytes : SUCCESS.val = SuccessBytes := by
  unfold SUCCESS SuccessBytes
  rfl

/-- 結果がちょうど `success`。 -/
def Success (result : Slice Std.U8) : Prop := result.val = SuccessBytes

/-- `succeeded` は panic せず、結果がちょうど `success` のときだけ `true` を返す。Check unresolved comments に success を
載せるのは、再評価が success のときだけ。

Quint: `models/tooling/workflow_ops.qnt` の `statusSuccessOnlyOnSuccess` -/
@[step]
theorem statusSuccessOnlyOnSuccess (result : Slice Std.U8) :
    succeeded result ⦃ b => b = true ↔ Success result ⦄ := by
  unfold succeeded Success
  rw [← success_bytes]
  exact equal_spec result SUCCESS

/-- `merge_group` の 11 バイト（ASCII）。Rust の定数を参照せずに書く。 -/
def MergeGroupBytes : List Std.U8 :=
  [109#u8, 101#u8, 114#u8, 103#u8, 101#u8, 95#u8, 103#u8, 114#u8, 111#u8, 117#u8, 112#u8]

theorem merge_group_bytes : MERGE_GROUP.val = MergeGroupBytes := by
  unfold MERGE_GROUP MergeGroupBytes
  rfl

/-- イベントがちょうど `merge_group`。 -/
def MergeGroup (event : Slice Std.U8) : Prop := event.val = MergeGroupBytes

@[step]
theorem is_merge_group_spec (event : Slice Std.U8) :
    is_merge_group event ⦃ b => b = true ↔ MergeGroup event ⦄ := by
  unfold is_merge_group MergeGroup
  rw [← merge_group_bytes]
  exact equal_spec event MERGE_GROUP

/-- Fraktory CI Gate を通すのは、先頭 6 件（`ci`・`check`・`quint`・`veil`・`aislop`・`lean`）がどれもちょうど `success` で、かつ `qnt_mutants` がちょうど `success` か
（`merge_group` に限り）空文字のときだけ。`pull_request` での空文字と、両イベントでの `skipped`・`failure`・`cancelled` は通さない。

Quint: `models/tooling/workflow_gate_veil.qnt` の `gatePassesOnlyWhenAllSucceed` -/
theorem gatePassesOnlyWhenAllSucceed (event ci check quint veil aislop lean qnt_mutants : Slice Std.U8) :
    all_succeeded event ci check quint veil aislop lean qnt_mutants ⦃ b => b = true ↔
      Success ci ∧ Success check ∧ Success quint ∧ Success veil ∧ Success aislop ∧ Success lean ∧
        (Success qnt_mutants ∨ (MergeGroup event ∧ qnt_mutants.val = [])) ⦄ := by
  unfold all_succeeded
  step as ⟨ b_ci, hb_ci ⟩
  cases b_ci
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
    intro hci
    exact Bool.noConfusion (hb_ci.mpr hci)
  · simp only [↓reduceIte]
    step as ⟨ b_check, hb_check ⟩
    cases b_check
    · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
      intro _ hcheck
      exact Bool.noConfusion (hb_check.mpr hcheck)
    · simp only [↓reduceIte]
      step as ⟨ b_quint, hb_quint ⟩
      cases b_quint
      · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
        intro _ _ hquint
        exact Bool.noConfusion (hb_quint.mpr hquint)
      · simp only [↓reduceIte]
        step as ⟨ b_veil, hb_veil ⟩
        cases b_veil
        · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
          intro _ _ _ hveil
          exact Bool.noConfusion (hb_veil.mpr hveil)
        · simp only [↓reduceIte]
          step as ⟨ b_aislop, hb_aislop ⟩
          cases b_aislop
          · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
            intro _ _ _ _ haislop
            exact Bool.noConfusion (hb_aislop.mpr haislop)
          · simp only [↓reduceIte]
            step as ⟨ b_lean, hb_lean ⟩
            cases b_lean
            · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
              intro _ _ _ _ _ hlean
              exact Bool.noConfusion (hb_lean.mpr hlean)
            · simp only [↓reduceIte]
              step as ⟨ b_qnt, hb_qnt ⟩
              cases b_qnt
              · simp only [Bool.false_eq_true, ↓reduceIte]
                step as ⟨ b_mg, hb_mg ⟩
                cases b_mg
                · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, false_iff, not_and]
                  intro _ _ _ _ _ _ hq
                  rcases hq with hqs | ⟨hmg, _⟩
                  · exact Bool.noConfusion (hb_qnt.mpr hqs)
                  · exact Bool.noConfusion (hb_mg.mpr hmg)
                · simp only [↓reduceIte]
                  step as ⟨ b_empty, hb_empty ⟩
                  simp only [Slice.length, List.length_eq_zero_iff] at hb_empty
                  have hci := hb_ci.mp rfl
                  have hcheck := hb_check.mp rfl
                  have hquint := hb_quint.mp rfl
                  have hveil := hb_veil.mp rfl
                  have haislop := hb_aislop.mp rfl
                  have hlean := hb_lean.mp rfl
                  have hmg := hb_mg.mp rfl
                  have hnot_qnt : ¬ Success qnt_mutants := fun h => Bool.noConfusion (hb_qnt.mpr h)
                  constructor
                  · intro he
                    exact ⟨hci, hcheck, hquint, hveil, haislop, hlean, Or.inr ⟨hmg, hb_empty.mp he⟩⟩
                  · intro h
                    rcases h.2.2.2.2.2.2 with hqs | ⟨_, hempty⟩
                    · exact absurd hqs hnot_qnt
                    · exact hb_empty.mpr hempty
              · simp only [↓reduceIte, WP.spec_ok, true_iff]
                exact ⟨hb_ci.mp rfl, hb_check.mp rfl, hb_quint.mp rfl, hb_veil.mp rfl, hb_aislop.mp rfl,
                  hb_lean.mp rfl, Or.inl (hb_qnt.mp rfl)⟩

/-! ### CI の checkout

非形式の筋: `parent_count` のループは、行の始まり `start` が見出しの長さ以下で、数えた親が 3 以下であることを保つ。
`line_end` は `start` 以上で長さ以下を返し、空の行か最後の行なら止まり、ほかは次の行の始まりが今の行より後ろに進む。
`next_count` は数えた親が 3 未満のときだけ呼ばれ、1 足しても 3 を超えない。 -/

/-- `starts_with_parent` は panic せず、`true` なら行の始まりから `parent ` の 7 バイトが行に収まる。 -/
@[step]
theorem starts_with_parent_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    starts_with_parent text start «end» ⦃ b => b = true → start.val + 7 ≤ «end».val ⦄ := by
  unfold starts_with_parent
  simp only [PARENT_LEN]
  step*

@[step]
theorem blank_spec (byte : Std.U8) : blank byte ⦃ _ => True ⦄ := by
  unfold blank
  step*

@[step]
theorem skip_blanks_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    skip_blanks text start «end» ⦃ _ => True ⦄ := by
  unfold skip_blanks skip_blanks_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => text.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold skip_blanks_loop.body
    step*
  · trivial

@[step]
theorem field_end_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    field_end text start «end» ⦃ _ => True ⦄ := by
  unfold field_end field_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => text.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold field_end_loop.body
    step*
  · trivial

@[step]
theorem equal_range_loop_spec (text : Slice Std.U8) (start : Std.Usize) (expected : Slice Std.U8) (index : Std.Usize)
    (_h : start.val + expected.length ≤ text.length) :
    equal_range_loop text start expected index ⦃ _ => True ⦄ := by
  unfold equal_range_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => expected.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold equal_range_loop.body
    step*
  · trivial

@[step]
theorem equal_range_spec (text : Slice Std.U8) (start «end» : Std.Usize) (expected : Slice Std.U8) :
    equal_range text start «end» expected ⦃ _ => True ⦄ := by
  unfold equal_range
  step*

@[step]
theorem equal_ranges_loop_spec (left : Slice Std.U8) (left_start : Std.Usize)
    (right : Slice Std.U8) (right_start len index : Std.Usize)
    (_hl : left_start.val + len.val ≤ left.length)
    (_hr : right_start.val + len.val ≤ right.length) :
    equal_ranges_loop left left_start right right_start len index ⦃ _ => True ⦄ := by
  unfold equal_ranges_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => len.val + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold equal_ranges_loop.body
    step*
  · trivial

@[step]
theorem equal_ranges_spec (left : Slice Std.U8) (left_start left_end : Std.Usize)
    (right : Slice Std.U8) (right_start right_end : Std.Usize) :
    equal_ranges left left_start left_end right right_start right_end ⦃ _ => True ⦄ := by
  unfold equal_ranges
  step*

theorem contains_line_loop_no_panic (lines target : Slice Std.U8) (start : Std.Usize)
    (hs : start.val ≤ lines.length) :
    contains_line_loop lines target start ⦃ _ => True ⦄ := by
  unfold contains_line_loop
  apply loop.spec_decr_nat (fun (s : Std.Usize) => lines.length + 1 - s.val)
    (fun (s : Std.Usize) => s.val ≤ lines.length)
  · intro s hs'
    unfold contains_line_loop.body
    step*
  · exact hs

@[step]
theorem contains_line_no_panic (lines target : Slice Std.U8) :
    contains_line lines target ⦃ _ => True ⦄ :=
  contains_line_loop_no_panic lines target 0#usize (by simp)

@[step]
theorem base_matches_no_panic (header : Slice Std.U8) (field_start field_end : Std.Usize)
    (base base_first_parents : Slice Std.U8) :
    base_matches header field_start field_end base base_first_parents ⦃ _ => True ⦄ := by
  unfold base_matches
  step*

@[step]
theorem next_count_spec (header : Slice Std.U8) (start «end» parents : Std.Usize)
    (base head base_first_parents : Slice Std.U8) (_hp : parents.val < 3) :
    next_count header start «end» parents base head base_first_parents ⦃ c => c.val ≤ 3 ⦄ := by
  unfold next_count
  step*
  split
  · step*
  · split
    · step*
    · simp only [bind_ok, Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
      scalar_tac

theorem parent_count_loop_spec (header base head base_first_parents : Slice Std.U8) (parents start : Std.Usize)
    (hp : parents.val ≤ 3) (hs : start.val ≤ header.length) :
    parent_count_loop header base head base_first_parents parents start ⦃ _ => True ⦄ := by
  unfold parent_count_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Std.Usize) => header.length + 1 - p.2.val)
    (fun (p : Std.Usize × Std.Usize) => p.1.val ≤ 3 ∧ p.2.val ≤ header.length)
  · rintro ⟨p, s⟩ ⟨hp', hs'⟩
    unfold parent_count_loop.body
    simp only [PARENT_LEN]
    step*
    split
    · step*
    · step*
  · exact ⟨hp, hs⟩

@[step]
theorem parent_count_spec (header base head base_first_parents : Slice Std.U8) :
    parent_count header base head base_first_parents ⦃ _ => True ⦄ :=
  parent_count_loop_spec header base head base_first_parents 0#usize 0#usize (by simp) (by simp)

/-- `test_merge` は panic せず、テストマージと認めるのは base と head がどちらも空でないときだけ。

Quint: `models/tooling/workflow_ci.qnt` の `testMergeNeedsBaseThenHead`（base と head が空でないことの部分） -/
theorem testMergeNeedsBaseAndHead (header base head base_first_parents : Slice Std.U8) :
    test_merge header base head base_first_parents ⦃ b => b = true → base.length ≠ 0 ∧ head.length ≠ 0 ⦄ := by
  unfold test_merge
  step*

/-- マージキューの checkout を認めるのは、head が空でなく、checkout が head と同じバイト列のときだけ。

Quint: `models/tooling/workflow_ci.qnt` の `groupHeadNeedsSameCommit` -/
theorem groupHeadNeedsSameCommit (checkout head : Slice Std.U8) :
    merge_group_head checkout head ⦃ b => b = true ↔ head.length ≠ 0 ∧ checkout.val = head.val ⦄ := by
  unfold merge_group_head
  step*

/-! ### マージキューの PR -/

@[step]
theorem digit_spec (byte : Std.U8) : digit byte ⦃ _ => True ⦄ := by
  unfold digit
  step*

theorem digits_end_loop_spec (head_ref : Slice Std.U8) (start e : Std.Usize) (h : start.val ≤ e.val) :
    digits_end_loop head_ref e ⦃ r => start.val ≤ r.val ⦄ := by
  unfold digits_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => head_ref.length + 1 - i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val)
  · intro i hi
    unfold digits_end_loop.body
    step*
  · exact h

@[step]
theorem digits_end_spec (head_ref : Slice Std.U8) (start : Std.Usize) :
    digits_end head_ref start ⦃ r => start.val ≤ r.val ⦄ :=
  digits_end_loop_spec head_ref start start (le_refl _)

@[step]
theorem lower_hex_from_spec (head_ref : Slice Std.U8) (start : Std.Usize) :
    lower_hex_from head_ref start ⦃ _ => True ⦄ := by
  unfold lower_hex_from lower_hex_from_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => head_ref.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold lower_hex_from_loop.body
    step*
  · trivial

/-- `queue_pr_number` は panic せず、番号を返すなら、番号は空でなく、ref の中にあり、後ろに `-` を読む場所がある。

Quint: `models/tooling/workflow_ops.qnt` の `queueNumberNeedsQueueRef`（番号の範囲の部分） -/
theorem queueNumberNeedsQueueRef (head_ref : Slice Std.U8) :
    queue_pr_number head_ref ⦃ r => ∀ s e, r = some (s, e) → s.val < e.val ∧ e.val < head_ref.length ⦄ := by
  unfold queue_pr_number
  step*

/-! ### CI で Lean の検査を走らせるか -/

open workflow.lean_changes.observations workflow.lean_changes.reason workflow.lean_changes.step
open workflow.lean_changes.need workflow.lean_changes.relevant workflow.lean_changes.base_source

/-- 求めたものが、まだ観測していないもの。 -/
def NotObserved (o : Observations) : Need → Prop
  | .BaseIsCommit => o.base_is_commit = none
  | .RelevantChange => o.relevant_change = none

/-- `decide` はどの入力でも panic せず、求めるのはまだ観測していないものだけ。xtask のループは観測の項目の数（2）
以内で止まる。 -/
theorem lean_decide_observe_spec (base : Slice Std.U8) (o : Observations) :
    workflow.lean_changes.decide.decide base o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold workflow.lean_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [NotObserved, *])

/-- 比べられる base が無い（空か `0` だけ、またはコミットでない）なら、追加の観測を求めずに終了し、走らせる。
pull_request、merge_group、push のほかのイベントでは、xtask は空の base を渡すので、ここに入る。

Quint: `models/tooling/workflow_ci.qnt` の `leanNoBaseRuns`、`leanOtherEventsRun` -/
theorem leanNoBaseRuns (base : Slice Std.U8) (o : Observations)
    (h : MutateModel.EmptyOrZeros base ∨ o.base_is_commit = some false) :
    workflow.lean_changes.decide.decide base o ⦃ s => ∃ r, s = .Finish r ∧ Reason.runs r = ok true ⦄ := by
  unfold workflow.lean_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (
    rcases h with hzero | hnot
    · simp [Reason.runs, *]
    · cases c <;> simp [Reason.runs, *]
  )

/-- 飛ばすのは、base が空でも `0` だけでもなく、コミットであることを観測し、関係するファイルが変わっていないことを
観測したときだけ。

Quint: `models/tooling/workflow_ci.qnt` の `leanSkipNeedsNoRelevantChange` -/
theorem leanSkipNeedsNoRelevantChange (base : Slice Std.U8) (o : Observations) :
    workflow.lean_changes.decide.decide base o ⦃ s => ∀ r, s = .Finish r → Reason.runs r = ok false →
      ¬ MutateModel.EmptyOrZeros base ∧ o.base_is_commit = some true ∧ o.relevant_change = some false ⦄ := by
  unfold workflow.lean_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [Reason.runs, *])

/-- 比べられる base があり、関係するファイルが変わっていないと観測したら、飛ばす。判定が「いつも走らせる」に
退化していない。

Quint: `models/tooling/workflow_ci.qnt` の `leanUnchangedSkips` -/
theorem leanUnchangedSkips (base : Slice Std.U8) (o : Observations) (h : ¬ MutateModel.EmptyOrZeros base)
    (hc : o.base_is_commit = some true) (hr : o.relevant_change = some false) :
    workflow.lean_changes.decide.decide base o ⦃ s => s = .Finish .Unchanged ∧ Reason.runs .Unchanged = ok false ⦄ := by
  unfold workflow.lean_changes.decide.decide
  obtain ⟨c, r⟩ := o
  simp only at hc hr
  subst hc hr
  step as ⟨ b, hb ⟩
  cases b
  · exact absurd (hb.mp rfl) h
  · simp [Reason.runs]

/-- `BaseSource::of` は panic しない。 -/
theorem of_no_panic (event : Slice Std.U8) : BaseSource.of event ⦃ _ => True ⦄ := by
  unfold BaseSource.of
  step*

@[step]
theorem lean_starts_with_loop_spec (path : Slice Std.U8) (start : Std.Usize) (prefix_ : Slice Std.U8) (i : Std.Usize)
    (_hb : start.val + prefix_.length ≤ path.length) (hi : i.val ≤ prefix_.length) :
    workflow.lean_changes.relevant.starts_with_loop path start prefix_ i ⦃ _ => True ⦄ := by
  unfold workflow.lean_changes.relevant.starts_with_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => prefix_.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ prefix_.length)
  · intro idx hidx
    unfold workflow.lean_changes.relevant.starts_with_loop.body
    step*
  · exact hi

@[step]
theorem lean_starts_with_spec (path : Slice Std.U8) (start «end» : Std.Usize) (prefix_ : Slice Std.U8) :
    workflow.lean_changes.relevant.starts_with path start «end» prefix_ ⦃ b =>
      b = true → start.val + prefix_.length ≤ «end».val ∧ «end».val ≤ path.length ⦄ := by
  unfold workflow.lean_changes.relevant.starts_with
  step*

@[step]
theorem lean_crate_or_tool_loop0_spec (path : Slice Std.U8) («end» slash : Std.Usize)
    (_he : «end».val ≤ path.length) (hs : slash.val ≤ «end».val) :
    workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop0 path «end» slash ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop0
  apply loop.spec_decr_nat (fun (s : Std.Usize) => «end».val - s.val)
    (fun (s : Std.Usize) => s.val ≤ «end».val)
  · intro s hs'
    unfold workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop0.body
    step*
  · exact hs

@[step]
theorem lean_crate_or_tool_loop1_spec (path : Slice Std.U8) («end» slash : Std.Usize)
    (_he : «end».val ≤ path.length) (hs : slash.val ≤ «end».val) :
    workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop1 path «end» slash ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop1
  apply loop.spec_decr_nat (fun (s : Std.Usize) => «end».val - s.val)
    (fun (s : Std.Usize) => s.val ≤ «end».val)
  · intro s hs'
    unfold workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest_loop1.body
    step*
  · exact hs

@[step]
theorem lean_crate_or_tool_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest path start «end» ⦃ _ => True ⦄ := by
  unfold workflow.lean_changes.relevant.is_crate_or_tool_source_or_manifest
  step*

@[step]
theorem lean_relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    workflow.lean_changes.relevant.relevant path start «end» ⦃ _ => True ⦄ := by
  unfold workflow.lean_changes.relevant.relevant
  step*

/-- `any_relevant` は、どの変更したファイルの一覧でも panic しない。 -/
theorem lean_any_relevant_no_panic (changed : Slice Std.U8) :
    workflow.lean_changes.relevant.any_relevant changed ⦃ _ => True ⦄ := by
  unfold workflow.lean_changes.relevant.any_relevant workflow.lean_changes.relevant.any_relevant_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold workflow.lean_changes.relevant.any_relevant_loop.body
    step*
  · trivial

/-! ### イベントで run とジョブができるか

非形式の筋: 値の真偽と等しさは、値の形ごとに場合分けすれば決まる。`!`、`&&`、`||`、`==`、`!=` の節の値は、
子の値を `at` で読んで決まる。`at` は前の節だけを配列から読み、ほかは `undefined` を返す。`decide` は購読して
いなければ式を見ずに NoRun を返し、購読していれば入口の値の真偽で Evaluated か Skipped を決める。`any_truthy` の
ループの不変条件は、「見た入口はどれも節の中にあり、`found` は見た入口に真のものがあるときだけ真」。 -/

/-- `workflow.qnt` の `truthy`。`undefined`、`null`、`false`、`0`、空の文字列（番号 0）のほかは真。 -/
def Truthy : Value → Prop
  | .Undefined => False
  | .Null => False
  | .Boolean b => b = true
  | .Number n => n ≠ 0#u64
  | .Text i => i ≠ 0#u32
  | .Object _ => True

@[step]
theorem truthy_spec (v : Value) : Value.truthy v ⦃ b => b = true ↔ Truthy v ⦄ := by
  unfold Value.truthy
  cases v <;> simp [Truthy]

/-- `workflow.qnt` の `same`。同じ形で同じ中身のときだけ等しい。 -/
@[step]
theorem same_spec (a b : Value) : Value.same a b ⦃ r => r = true ↔ a = b ⦄ := by
  unfold Value.same
  cases a <;> cases b <;> simp

/-- `undefined` と `null` は、どちらも偽で、互いに等しくない。

Quint: `models/tooling/workflow.qnt` の `undefinedIsNotNull` -/
theorem undefinedIsNotNull :
    Value.same .Undefined .Null = ok false ∧ Value.truthy .Undefined = ok false ∧ Value.truthy .Null = ok false := by
  refine ⟨?_, ?_, ?_⟩ <;> rfl

/-- `workflow.qnt` の `at`。前の節（`child < index`）で配列の中なら、その値。ほかは `undefined`。 -/
def At (values : Array Value 64#usize) (child index : Std.Usize) : Value :=
  if child.val < index.val ∧ child.val < 64 then (values.val[child.val]?).getD .Undefined else .Undefined

@[step]
theorem at_spec (values : Array Value 64#usize) (child index : Std.Usize) :
    workflow.trigger.evaluate.at values child index ⦃ v => v = At values child index ⦄ := by
  unfold workflow.trigger.evaluate.at At
  simp only [CAPACITY]
  have hlen : values.val.length = 64 := by simp
  split
  · split
    · step as ⟨ v, hv ⟩
      have hc1 : child.val < index.val := by scalar_tac
      have hc2 : child.val < 64 := by scalar_tac
      have hcl : child.val < values.val.length := by scalar_tac
      simp only [hv, hc1, hc2, and_self, ↓reduceIte, List.getElem?_eq_getElem hcl, Option.getD_some]
    · have hc2 : ¬ child.val < 64 := by scalar_tac
      simp [hc2]
  · have hc1 : ¬ child.val < index.val := by scalar_tac
    simp [hc1]

/-- `!` の節は、子が偽のときだけ真の、真偽値。

Quint: `models/tooling/workflow.qnt` の `operatorsKeepTheirMeaning`（`not`） -/
theorem notIsBool (child : Std.Usize) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of (.Not child) values index ⦃ v => ∃ b, v = .Boolean b ∧ (b = true ↔ ¬ Truthy (At values child index)) ⦄ := by
  unfold value_of
  step*

/-- `&&` の節は、左が真なら右の値、偽なら左の値そのもの。

Quint: `models/tooling/workflow.qnt` の `operatorsKeepTheirMeaning`（`and`） -/
theorem andKeepsAnOperand (l r : Std.Usize) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of (.And l r) values index ⦃ v => (Truthy (At values l index) → v = At values r index) ∧
      (¬ Truthy (At values l index) → v = At values l index) ⦄ := by
  unfold value_of
  step as ⟨ a, ha ⟩
  subst ha
  step as ⟨ b, hb ⟩
  split
  · rename_i hbt
    step as ⟨ c, hc ⟩
    exact ⟨fun _ => hc, fun hn => absurd (hb.mp hbt) hn⟩
  · rename_i hbf
    simp only [WP.spec_ok]
    exact ⟨fun ht => absurd (hb.mpr ht) hbf, fun _ => trivial⟩

/-- `||` の節は、左が真なら左の値、偽なら右の値そのもの。

Quint: `models/tooling/workflow.qnt` の `operatorsKeepTheirMeaning`（`or`） -/
theorem orKeepsAnOperand (l r : Std.Usize) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of (.Or l r) values index ⦃ v => (Truthy (At values l index) → v = At values l index) ∧
      (¬ Truthy (At values l index) → v = At values r index) ⦄ := by
  unfold value_of
  step as ⟨ a, ha ⟩
  subst ha
  step as ⟨ b, hb ⟩
  split
  · rename_i hbt
    simp only [WP.spec_ok]
    exact ⟨fun _ => trivial, fun hn => absurd (hb.mp hbt) hn⟩
  · rename_i hbf
    step as ⟨ c, hc ⟩
    exact ⟨fun ht => absurd (hb.mpr ht) hbf, fun _ => hc⟩

/-- `==` の節は、左右が同じときだけ真の、真偽値。

Quint: `models/tooling/workflow.qnt` の `operatorsKeepTheirMeaning`（`eq`） -/
theorem equalIsSame (l r : Std.Usize) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of (.Equal l r) values index ⦃ v => ∃ b, v = .Boolean b ∧ (b = true ↔ At values l index = At values r index) ⦄ := by
  unfold value_of
  step*

/-- `!=` の節は、左右が違うときだけ真の、真偽値。

Quint: `models/tooling/workflow.qnt` の `operatorsKeepTheirMeaning`（`ne`） -/
theorem notEqualIsNotSame (l r : Std.Usize) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of (.NotEqual l r) values index ⦃ v => ∃ b, v = .Boolean b ∧
      (b = true ↔ At values l index ≠ At values r index) ⦄ := by
  unfold value_of
  step*

@[step]
theorem value_of_spec (n : Node) (values : Array Value 64#usize) (index : Std.Usize) :
    value_of n values index ⦃ _ => True ⦄ := by
  unfold value_of
  cases n <;> step*

@[step]
theorem children_before_spec (n : Node) (index : Std.Usize) : children_before n index ⦃ _ => True ⦄ := by
  unfold children_before
  cases n <;> step*

@[step]
theorem ordered_spec (nodes : Slice Node) : ordered nodes ⦃ _ => True ⦄ := by
  unfold ordered ordered_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => nodes.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold ordered_loop.body
    step*
  · trivial

@[step]
theorem evaluate_loop_spec (nodes : Slice Node) (values : Array Value 64#usize) (index : Std.Usize)
    (_hn : nodes.length ≤ 64) (hi : index.val ≤ nodes.length) :
    evaluate_loop nodes values index ⦃ _ => True ⦄ := by
  unfold evaluate_loop
  apply loop.spec_decr_nat (fun (p : Array Value 64#usize × Std.Usize) => nodes.length + 1 - p.2.val)
    (fun (p : Array Value 64#usize × Std.Usize) => p.2.val ≤ nodes.length)
  · rintro ⟨a, i⟩ hi'
    unfold evaluate_loop.body
    step*
  · exact hi

/-- `evaluate` は、どの式の並びでも panic しない。 -/
@[step]
theorem evaluate_no_panic (nodes : Slice Node) : evaluate nodes ⦃ _ => True ⦄ := by
  unfold evaluate
  simp only [CAPACITY]
  split
  · simp
  · step*

/-- 入口がどれも節の中（`len` 未満で、配列の大きさ 64 未満）にある。 -/
def EntriesInside (entries : Slice Std.Usize) (len : Std.Usize) : Prop :=
  ∀ e ∈ entries.val, e.val < len.val ∧ e.val < 64

/-- 入口 `e` が配列の中にあり、その値が真。 -/
def EntryTruthy (values : Array Value 64#usize) (e : Std.Usize) : Prop :=
  e.val < 64 ∧ Truthy ((values.val[e.val]?).getD .Undefined)

/-- 入口のどれかの値が真。 -/
def SomeEntryTruthy (values : Array Value 64#usize) (entries : Slice Std.Usize) : Prop :=
  ∃ e ∈ entries.val, EntryTruthy values e

theorem entries_inside_loop_spec (entries : Slice Std.Usize) (len index : Std.Usize)
    (h : index.val ≤ entries.length)
    (hpre : ∀ j (hj : j < index.val), (entries.val[j]'(by scalar_tac)).val < len.val ∧
      (entries.val[j]'(by scalar_tac)).val < 64) :
    workflow.trigger.decide.entries_inside_loop entries len index ⦃ b => b = true ↔ EntriesInside entries len ⦄ := by
  unfold workflow.trigger.decide.entries_inside_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => entries.length - i.val)
    (fun (i : Std.Usize) => ∃ (hi : i.val ≤ entries.length), ∀ j (hj : j < i.val),
      (entries.val[j]'(by scalar_tac)).val < len.val ∧ (entries.val[j]'(by scalar_tac)).val < 64)
  · rintro i ⟨hi, hipre⟩
    unfold workflow.trigger.decide.entries_inside_loop.body
    simp only [CAPACITY]
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      have hmem : x ∈ entries.val := by rw [hx]; apply List.getElem_mem
      split
      · rename_i hge
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro hall
        have hx1 := (hall x hmem).1
        scalar_tac
      · rename_i hlt2
        split
        · rename_i hge
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro hall
          have hx2 := (hall x hmem).2
          scalar_tac
        · rename_i hlt3
          step as ⟨ i', hi' ⟩
          refine ⟨⟨by scalar_tac, ?_⟩, by scalar_tac⟩
          intro j hj
          by_cases hji : j < i.val
          · exact hipre j hji
          · have hjeq : j = i.val := by scalar_tac
            subst hjeq
            rw [← hx]
            exact ⟨by scalar_tac, by scalar_tac⟩
    · rename_i hge
      simp only [WP.spec_ok, true_iff]
      intro e he
      obtain ⟨j, hj, rfl⟩ := List.getElem_of_mem he
      exact hipre j (by scalar_tac)
  · exact ⟨h, hpre⟩

@[step]
theorem entries_inside_spec (entries : Slice Std.Usize) (len : Std.Usize) :
    workflow.trigger.decide.entries_inside entries len ⦃ b => b = true ↔ EntriesInside entries len ⦄ :=
  entries_inside_loop_spec entries len 0#usize (by simp) (by simp)

theorem any_truthy_loop_spec (values : Array Value 64#usize) (entries : Slice Std.Usize) (index : Std.Usize)
    (h : index.val ≤ entries.length)
    (hpre : ∀ j (hj : j < index.val), ¬ EntryTruthy values (entries.val[j]'(by scalar_tac))) :
    workflow.trigger.decide.any_truthy_loop values entries index ⦃ b => b = true ↔ SomeEntryTruthy values entries ⦄ := by
  have hlen : values.val.length = 64 := by simp
  unfold workflow.trigger.decide.any_truthy_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => entries.length - i.val)
    (fun (i : Std.Usize) => ∃ (hi : i.val ≤ entries.length), ∀ j (hj : j < i.val),
      ¬ EntryTruthy values (entries.val[j]'(by scalar_tac)))
  · rintro i ⟨hi, hipre⟩
    unfold workflow.trigger.decide.any_truthy_loop.body
    simp only [CAPACITY]
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      have hmem : x ∈ entries.val := by rw [hx]; apply List.getElem_mem
      split
      · rename_i hcap
        have hxl : x.val < values.val.length := by scalar_tac
        step as ⟨ v, hv ⟩
        step as ⟨ b, hb ⟩
        have hget : (values.val[x.val]?).getD .Undefined = v := by
          rw [hv, List.getElem?_eq_getElem hxl]
          rfl
        split
        · rename_i hbt
          simp only [WP.spec_ok, true_iff]
          exact ⟨x, hmem, by scalar_tac, by rw [hget]; exact hb.mp hbt⟩
        · rename_i hbf
          step as ⟨ i', hi' ⟩
          refine ⟨⟨by scalar_tac, ?_⟩, by scalar_tac⟩
          intro j hj
          by_cases hji : j < i.val
          · exact hipre j hji
          · have hjeq : j = i.val := by scalar_tac
            subst hjeq
            rw [← hx]
            rintro ⟨_, ht⟩
            rw [hget] at ht
            exact hbf (hb.mpr ht)
      · rename_i hcap
        step as ⟨ i', hi' ⟩
        refine ⟨⟨by scalar_tac, ?_⟩, by scalar_tac⟩
        intro j hj
        by_cases hji : j < i.val
        · exact hipre j hji
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hx]
          rintro ⟨hl, _⟩
          exact hcap (by scalar_tac)
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨e, he, het⟩
      obtain ⟨j, hj, rfl⟩ := List.getElem_of_mem he
      exact hipre j (by scalar_tac) het
  · exact ⟨h, hpre⟩

@[step]
theorem any_truthy_spec (values : Array Value 64#usize) (entries : Slice Std.Usize) :
    workflow.trigger.decide.any_truthy values entries ⦃ b => b = true ↔ SomeEntryTruthy values entries ⦄ :=
  any_truthy_loop_spec values entries 0#usize (by simp) (by intro j hj; simp at hj)

/-- 購読していないイベントは、式を見ずに run を作らない。

Quint: `models/tooling/workflow.qnt` の `unsubscribedNeverRuns` -/
theorem unsubscribedNeverRuns (nodes : Slice Node) (entries : Slice Std.Usize) :
    workflow.trigger.decide.decide false nodes entries ⦃ r => r = some .NoRun ⦄ := by
  unfold workflow.trigger.decide.decide
  simp

/-- 購読していて、式の並びを評価した値が `values` なら、ジョブができる（Evaluated）のは入口がどれも節の中にあり、
どれかの値が真のときだけ。run はできてジョブが飛ばされる（Skipped）のは、入口がどれも節の中にあり、どの値も真で
ないときだけ。入口がどれも節の中にあれば、どちらかになる。

Quint: `models/tooling/workflow.qnt` の `evaluatedNeedsTruthyEntry`、`skippedNeedsNoTruthyEntry`、`subscribedValidRuns` -/
theorem evaluatedNeedsTruthyEntry (nodes : Slice Node) (entries : Slice Std.Usize) (values : Array Value 64#usize)
    (h : evaluate nodes = ok (some values)) :
    workflow.trigger.decide.decide true nodes entries ⦃ r =>
      (r = some .Evaluated ↔ EntriesInside entries (Slice.len nodes) ∧ SomeEntryTruthy values entries) ∧
      (r = some .Skipped ↔ EntriesInside entries (Slice.len nodes) ∧ ¬ SomeEntryTruthy values entries) ∧
      (r = none ↔ ¬ EntriesInside entries (Slice.len nodes)) ⦄ := by
  unfold workflow.trigger.decide.decide
  split
  · step as ⟨ b, hb ⟩
    split
    · rename_i hbt
      rw [h]
      simp only [bind_ok]
      step as ⟨ b1, hb1 ⟩
      have hei := hb.mp hbt
      split
      · rename_i hb1t
        have hset := hb1.mp hb1t
        simp [hei, hset]
      · rename_i hb1f
        have hset : ¬ SomeEntryTruthy values entries := fun hs => hb1f (hb1.mpr hs)
        simp [hei, hset]
    · rename_i hbf
      have hei : ¬ EntriesInside entries (Slice.len nodes) := fun he => hbf (hb.mpr he)
      simp [hei]
  · rename_i hne
    simp at hne

/-- `contains` のループは panic せず、名前が一覧にあるときだけ `true` を返す。 -/
theorem contains_loop_spec (list : Slice Std.U32) («name» : Std.U32) (index : Std.Usize)
    (h : index.val ≤ list.length) (hpre : ∀ j (hj : j < index.val), list.val[j]'(by scalar_tac) ≠ «name») :
    contains_loop list «name» index ⦃ b => b = true ↔ «name» ∈ list.val ⦄ := by
  unfold contains_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => list.length - i.val)
    (fun (i : Std.Usize) => ∃ (hi : i.val ≤ list.length), ∀ j (hj : j < i.val), list.val[j]'(by scalar_tac) ≠ «name»)
  · rintro i ⟨hi, hipre⟩
    unfold contains_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      split
      · rename_i heq
        simp only [WP.spec_ok, true_iff]
        rw [← heq, hx]
        apply List.getElem_mem
      · rename_i hne
        step as ⟨ i', hi' ⟩
        refine ⟨⟨by scalar_tac, ?_⟩, by scalar_tac⟩
        intro j hj
        by_cases hji : j < i.val
        · exact hipre j hji
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hx]
          exact hne
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro hmem
      obtain ⟨j, hj, hjeq⟩ := List.getElem_of_mem hmem
      exact hipre j (by scalar_tac) hjeq
  · exact ⟨h, hpre⟩

/-- `workflow.qnt` の `admits`。一覧を書いていないか、名前があって一覧に含まれる。 -/
def Admits (list : Option (Slice Std.U32)) («name» : Option Std.U32) : Prop :=
  match list with
  | none => True
  | some l => ∃ n, «name» = some n ∧ n ∈ l.val

@[step]
theorem admits_spec (list : Option (Slice Std.U32)) («name» : Option Std.U32) :
    admits list «name» ⦃ b => b = true ↔ Admits list «name» ⦄ := by
  unfold admits Admits
  cases list with
  | none => simp
  | some l =>
    cases «name» with
    | none => simp
    | some n =>
      simp only [Option.some.injEq, exists_eq_left']
      exact contains_loop_spec l n 0#usize (by simp) (by intro j hj; simp at hj)

/-- 購読するのは、`on:` に名前があり、`types:` と `branches:` が書いていないか、action と base を含むときだけ。
どちらも書いていなければ、どの action でも購読する。

Quint: `models/tooling/workflow.qnt` の `subscribedNeedsFilters`、`listedWithoutFiltersSubscribes` -/
theorem subscribedNeedsFilters (listed : Bool) (types : Option (Slice Std.U32)) (action : Option Std.U32)
    (branches : Option (Slice Std.U32)) (base : Option Std.U32) :
    subscribed listed types action branches base ⦃ b =>
      b = true ↔ listed = true ∧ Admits types action ∧ Admits branches base ⦄ := by
  unfold subscribed
  step*

/-! ### 消滅した merge_group 実行のスイープ -/

def QueuedBytes : List Std.U8 :=
  [113#u8, 117#u8, 101#u8, 117#u8, 101#u8, 100#u8]

def InProgressBytes : List Std.U8 :=
  [105#u8, 110#u8, 95#u8, 112#u8, 114#u8, 111#u8, 103#u8, 114#u8, 101#u8, 115#u8, 115#u8]

def WaitingBytes : List Std.U8 :=
  [119#u8, 97#u8, 105#u8, 116#u8, 105#u8, 110#u8, 103#u8]

def PendingBytes : List Std.U8 :=
  [112#u8, 101#u8, 110#u8, 100#u8, 105#u8, 110#u8, 103#u8]

def RequestedBytes : List Std.U8 :=
  [114#u8, 101#u8, 113#u8, 117#u8, 101#u8, 115#u8, 116#u8, 101#u8, 100#u8]

def QueuePrefixBytes : List Std.U8 :=
  [103#u8, 104#u8, 45#u8, 114#u8, 101#u8, 97#u8, 100#u8, 111#u8, 110#u8,
   108#u8, 121#u8, 45#u8, 113#u8, 117#u8, 101#u8, 117#u8, 101#u8, 47#u8]

/-- 実行の状態が未完了 5 状態のどれか。 -/
def UnfinishedStatus (status : Slice Std.U8) : Prop :=
  status.val = QueuedBytes ∨ status.val = InProgressBytes ∨ status.val = WaitingBytes ∨
    status.val = PendingBytes ∨ status.val = RequestedBytes

/-- `head_branch` が `gh-readonly-queue/` の後ろに 1 バイト以上持つマージキューブランチ。 -/
def QueueBranch (head_branch : Slice Std.U8) : Prop :=
  QueuePrefixBytes.length < head_branch.val.length ∧ Gate.HoldsAt head_branch.val 0 QueuePrefixBytes

private theorem sweep_merge_group_bytes : workflow.sweep.decide.MERGE_GROUP.val = MergeGroupBytes := by
  unfold workflow.sweep.decide.MERGE_GROUP MergeGroupBytes
  rfl

private theorem sweep_queued_bytes : workflow.sweep.decide.QUEUED.val = QueuedBytes := by
  unfold workflow.sweep.decide.QUEUED QueuedBytes
  rfl

private theorem sweep_in_progress_bytes : workflow.sweep.decide.IN_PROGRESS.val = InProgressBytes := by
  unfold workflow.sweep.decide.IN_PROGRESS InProgressBytes
  rfl

private theorem sweep_waiting_bytes : workflow.sweep.decide.WAITING.val = WaitingBytes := by
  unfold workflow.sweep.decide.WAITING WaitingBytes
  rfl

private theorem sweep_pending_bytes : workflow.sweep.decide.PENDING.val = PendingBytes := by
  unfold workflow.sweep.decide.PENDING PendingBytes
  rfl

private theorem sweep_requested_bytes : workflow.sweep.decide.REQUESTED.val = RequestedBytes := by
  unfold workflow.sweep.decide.REQUESTED RequestedBytes
  rfl

private theorem sweep_queue_prefix_bytes : workflow.sweep.decide.QUEUE_PREFIX.val = QueuePrefixBytes := by
  unfold workflow.sweep.decide.QUEUE_PREFIX QueuePrefixBytes
  rfl

@[step]
theorem is_merge_group_event_spec (event : Slice Std.U8) :
    workflow.sweep.decide.is_merge_group_event event ⦃ b => b = true ↔ MergeGroup event ⦄ := by
  unfold workflow.sweep.decide.is_merge_group_event MergeGroup
  rw [← sweep_merge_group_bytes]
  exact equal_spec event workflow.sweep.decide.MERGE_GROUP

@[step]
theorem is_unfinished_status_spec (status : Slice Std.U8) :
    workflow.sweep.decide.is_unfinished_status status ⦃ b => b = true ↔ UnfinishedStatus status ⦄ := by
  unfold workflow.sweep.decide.is_unfinished_status UnfinishedStatus
  rw [← sweep_queued_bytes, ← sweep_in_progress_bytes, ← sweep_waiting_bytes,
    ← sweep_pending_bytes, ← sweep_requested_bytes]
  step*

@[step]
theorem is_queue_branch_spec (head_branch : Slice Std.U8) :
    workflow.sweep.decide.is_queue_branch head_branch ⦃ b => b = true ↔ QueueBranch head_branch ⦄ := by
  unfold workflow.sweep.decide.is_queue_branch QueueBranch
  dsimp only
  split
  · rename_i hgt
    have hlt : QueuePrefixBytes.length < head_branch.val.length := by
      rw [← sweep_queue_prefix_bytes]
      exact hgt
    apply WP.spec_mono (Gate.holds_at_exact_spec head_branch 0#usize workflow.sweep.decide.QUEUE_PREFIX)
    intro b hb
    rw [sweep_queue_prefix_bytes] at hb
    simp only [UScalar.ofNatCore_val_eq] at hb
    exact ⟨fun h => ⟨hlt, hb.mp h⟩, fun ⟨_, h⟩ => hb.mpr h⟩
  · rename_i hle
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro ⟨hlt, _⟩
    apply hle
    rw [← sweep_queue_prefix_bytes] at hlt
    exact hlt

@[step]
theorem sweep_cancels_spec (d : workflow.sweep.decision.Decision) :
    workflow.sweep.decision.Decision.cancels d ⦃ b => b = true ↔ d = workflow.sweep.decision.Decision.Cancel ⦄ := by
  cases d <;> simp [workflow.sweep.decision.Decision.cancels]

/-- `workflow::sweep::decide` は panic せず、自身のブランチが生きており、候補ブランチが `Gone`、
自身の run ID ではなく、自身より前に作成され、イベントが `merge_group`、状態が未完了、
ブランチが `gh-readonly-queue/` 配下で、かつ自身のブランチと異なるときだけ `Cancel` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `sweepCancelsOnlyStaleMergeGroup`、`sweepStaleMergeGroupCancels` -/
@[step]
theorem sweepCancelsOnlyStaleMergeGroup
    («meta» : workflow.sweep.run_meta.RunMeta)
    (event status head_branch own_head_branch : Slice Std.U8) :
    workflow.sweep.decide.decide «meta» event status head_branch own_head_branch ⦃ d =>
      d = workflow.sweep.decision.Decision.Cancel ↔
        «meta».own_branch_live = true ∧
        «meta».branch_status = workflow.sweep.branch_status.BranchStatus.Gone ∧
        «meta».run_id ≠ «meta».own_run_id ∧
        «meta».created_at.val < «meta».own_created_at.val ∧
        MergeGroup event ∧
        UnfinishedStatus status ∧
        QueueBranch head_branch ∧
        head_branch.val ≠ own_head_branch.val ⦄ := by
  unfold workflow.sweep.decide.decide
  cases hlive : «meta».own_branch_live <;> cases hst : «meta».branch_status
  all_goals step*

/-- 有効なブランチ・状態不明・自身のブランチが一覧に無いときは絶対にキャンセルしない。

Quint: `models/tooling/workflow_ops.qnt` の `sweepNeverCancelsLiveOrUnknownBranch` -/
theorem sweepNeverCancelsLiveOrUnknownBranch
    («meta» : workflow.sweep.run_meta.RunMeta)
    (event status head_branch own_head_branch : Slice Std.U8) :
    workflow.sweep.decide.decide «meta» event status head_branch own_head_branch ⦃ d =>
      d = workflow.sweep.decision.Decision.Cancel →
        «meta».own_branch_live = true ∧
        «meta».branch_status = workflow.sweep.branch_status.BranchStatus.Gone ⦄ := by
  apply WP.spec_mono (sweepCancelsOnlyStaleMergeGroup «meta» event status head_branch own_head_branch)
  intro d hd hcancel
  obtain ⟨hlive, hgone, _⟩ := hd.mp hcancel
  exact ⟨hlive, hgone⟩

/-- 現在の run 自身・現在のブランチ・現在以降の実行は絶対にキャンセルしない。

Quint: `models/tooling/workflow_ops.qnt` の `sweepNeverCancelsOwnRunOrBranch` -/
theorem sweepNeverCancelsOwnRunOrBranch
    («meta» : workflow.sweep.run_meta.RunMeta)
    (event status head_branch own_head_branch : Slice Std.U8) :
    workflow.sweep.decide.decide «meta» event status head_branch own_head_branch ⦃ d =>
      d = workflow.sweep.decision.Decision.Cancel →
        «meta».run_id ≠ «meta».own_run_id ∧
        head_branch.val ≠ own_head_branch.val ∧
        «meta».created_at.val < «meta».own_created_at.val ⦄ := by
  apply WP.spec_mono (sweepCancelsOnlyStaleMergeGroup «meta» event status head_branch own_head_branch)
  intro d hd hcancel
  obtain ⟨_, _, hrid, hlt, _, _, _, hbr⟩ := hd.mp hcancel
  exact ⟨hrid, hbr, hlt⟩

/-- 条件をすべて満たす消滅済み `merge_group` 実行は必ず `Cancel` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `sweepStaleMergeGroupCancels` -/
theorem sweepStaleMergeGroupCancels
    («meta» : workflow.sweep.run_meta.RunMeta)
    (event status head_branch own_head_branch : Slice Std.U8)
    (hlive : «meta».own_branch_live = true)
    (hgone : «meta».branch_status = workflow.sweep.branch_status.BranchStatus.Gone)
    (hrid : «meta».run_id ≠ «meta».own_run_id)
    (hlt : «meta».created_at.val < «meta».own_created_at.val)
    (hmg : MergeGroup event)
    (hus : UnfinishedStatus status)
    (hqb : QueueBranch head_branch)
    (hbr : head_branch.val ≠ own_head_branch.val) :
    workflow.sweep.decide.decide «meta» event status head_branch own_head_branch ⦃ d =>
      d = workflow.sweep.decision.Decision.Cancel ⦄ := by
  apply WP.spec_mono (sweepCancelsOnlyStaleMergeGroup «meta» event status head_branch own_head_branch)
  intro d hd
  exact hd.mpr ⟨hlive, hgone, hrid, hlt, hmg, hus, hqb, hbr⟩

/-! ### `ignored-tests.yml` の `#[ignore]` 理由監査・陳腐化防止（#129） -/

@[step]
theorem ignored_issue_state_combine_spec
    (a b : workflow.ignored_tests.issue_state.IssueState) :
    workflow.ignored_tests.issue_state.IssueState.combine a b ⦃ s =>
      (s = workflow.ignored_tests.issue_state.IssueState.Open ↔
        a = workflow.ignored_tests.issue_state.IssueState.Open ∧
        b = workflow.ignored_tests.issue_state.IssueState.Open) ∧
      (s = workflow.ignored_tests.issue_state.IssueState.Unknown ↔
        a = workflow.ignored_tests.issue_state.IssueState.Unknown ∨
        b = workflow.ignored_tests.issue_state.IssueState.Unknown) ⦄ := by
  cases a <;> cases b <;> simp [workflow.ignored_tests.issue_state.IssueState.combine]

@[step]
theorem ignored_entry_verdict_allows_spec
    (v : workflow.ignored_tests.entry_verdict.EntryVerdict) :
    workflow.ignored_tests.entry_verdict.EntryVerdict.allows v ⦃ b =>
      b = true ↔
        v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowOpenIssue ∨
        v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowAllowlisted ⦄ := by
  cases v <;> simp [workflow.ignored_tests.entry_verdict.EntryVerdict.allows]

@[step]
theorem ignored_audit_verdict_passes_spec
    (v : workflow.ignored_tests.audit_verdict.AuditVerdict) :
    workflow.ignored_tests.audit_verdict.AuditVerdict.passes v ⦃ b =>
      b = true ↔ v = workflow.ignored_tests.audit_verdict.AuditVerdict.Pass ⦄ := by
  cases v <;> simp [workflow.ignored_tests.audit_verdict.AuditVerdict.passes]

/-- 理由なし `#[ignore]` は他の条件にかかわらず無条件で `RejectMissingReason` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `ignoredMissingReasonAlwaysRejected` -/
@[step]
theorem ignoredMissingReasonAlwaysRejected
    (input : workflow.ignored_tests.entry_input.EntryInput)
    (hno : input.has_reason = false) :
    workflow.ignored_tests.decide.decide_entry input ⦃ v =>
      v = workflow.ignored_tests.entry_verdict.EntryVerdict.RejectMissingReason ⦄ := by
  unfold workflow.ignored_tests.decide.decide_entry
  rw [hno]
  simp

/-- issue 番号付き `#[ignore]` は `Open` のときだけ許可され、`Closed` と `Unknown`（Fail Closed）は拒否される。

Quint: `models/tooling/workflow_ops.qnt` の `ignoredIssueRefRequiresOpen` -/
@[step]
theorem ignoredIssueRefRequiresOpen
    (input : workflow.ignored_tests.entry_input.EntryInput)
    (hreason : input.has_reason = true)
    (hissue : input.has_issue_ref = true) :
    workflow.ignored_tests.decide.decide_entry input ⦃ v =>
      (v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowOpenIssue ∨
       v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowAllowlisted) ↔
        input.issue_state = workflow.ignored_tests.issue_state.IssueState.Open ⦄ := by
  unfold workflow.ignored_tests.decide.decide_entry
  rw [hreason, hissue]
  cases input.issue_state <;> simp

/-- issue 番号なしの自由記述 `#[ignore]` は allowlist 登録済みのときだけ許可され、未登録は拒否される。

Quint: `models/tooling/workflow_ops.qnt` の `ignoredFreeFormRequiresAllowlist` -/
@[step]
theorem ignoredFreeFormRequiresAllowlist
    (input : workflow.ignored_tests.entry_input.EntryInput)
    (hreason : input.has_reason = true)
    (hno_issue : input.has_issue_ref = false) :
    workflow.ignored_tests.decide.decide_entry input ⦃ v =>
      (v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowOpenIssue ∨
       v = workflow.ignored_tests.entry_verdict.EntryVerdict.AllowAllowlisted) ↔
        input.allowlisted = true ⦄ := by
  unfold workflow.ignored_tests.decide.decide_entry
  rw [hreason, hno_issue]
  cases input.allowlisted <;> simp

/-- 監査全体は API 障害なし・拒否エントリ 0 件・陳腐化 allowlist 0 件のときだけ `Pass` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `ignoredAuditPassesOnlyWhenClean` -/
@[step]
theorem ignoredAuditPassesOnlyWhenClean
    (rejected_entries stale_allowlist : Std.U64)
    (api_failed : Bool) :
    workflow.ignored_tests.decide.decide_audit rejected_entries stale_allowlist api_failed ⦃ v =>
      v = workflow.ignored_tests.audit_verdict.AuditVerdict.Pass ↔
        api_failed = false ∧ rejected_entries.val = 0 ∧ stale_allowlist.val = 0 ⦄ := by
  unfold workflow.ignored_tests.decide.decide_audit
  cases api_failed
  · by_cases hrej : 0 < rejected_entries.val
    · have hgt : rejected_entries > 0#u64 := hrej
      have hne : rejected_entries.val ≠ 0 := Nat.ne_of_gt hrej
      by_cases hst : 0 < stale_allowlist.val
      · have hgt_st : stale_allowlist > 0#u64 := hst
        simp [hgt, hgt_st, hne]
      · have hle_st : ¬ (stale_allowlist > 0#u64) := hst
        simp [hgt, hle_st, hne]
    · have hle_rej : ¬ (rejected_entries > 0#u64) := hrej
      have hrej_zero : rejected_entries.val = 0 := Nat.eq_zero_of_not_pos hrej
      by_cases hst : 0 < stale_allowlist.val
      · have hgt_st : stale_allowlist > 0#u64 := hst
        have hne_st : stale_allowlist.val ≠ 0 := Nat.ne_of_gt hst
        simp [hle_rej, hgt_st, hne_st]
      · have hle_st : ¬ (stale_allowlist > 0#u64) := hst
        have hst_zero : stale_allowlist.val = 0 := Nat.eq_zero_of_not_pos hst
        simp [hle_rej, hle_st, hrej_zero, hst_zero]
  · simp

/-! ### `requirements-trace-daily.yml` の日次トレーサビリティ自動 issue 管理（#133） -/

/-- `MANAGED_ISSUE_MARKER`（`<!-- fraktory:requirements-trace-daily -->`）のバイト列。 -/
def ManagedIssueMarkerBytes : List Std.U8 :=
  [60#u8, 33#u8, 45#u8, 45#u8, 32#u8, 102#u8, 114#u8, 97#u8, 107#u8, 116#u8,
   111#u8, 114#u8, 121#u8, 58#u8, 114#u8, 101#u8, 113#u8, 117#u8, 105#u8,
   114#u8, 101#u8, 109#u8, 101#u8, 110#u8, 116#u8, 115#u8, 45#u8, 116#u8,
   114#u8, 97#u8, 99#u8, 101#u8, 45#u8, 100#u8, 97#u8, 105#u8, 108#u8,
   121#u8, 32#u8, 45#u8, 45#u8, 62#u8]

private theorem managed_issue_marker_bytes :
    workflow.requirements_trace_daily.decide.MANAGED_ISSUE_MARKER.val = ManagedIssueMarkerBytes := by
  unfold workflow.requirements_trace_daily.decide.MANAGED_ISSUE_MARKER ManagedIssueMarkerBytes
  rfl

@[step]
theorem daily_input_new_spec
    (trace_ok spec_sections_ok has_matching_open_issue api_failed : Bool) :
    workflow.requirements_trace_daily.daily_input.DailyInput.new
      trace_ok spec_sections_ok has_matching_open_issue api_failed ⦃ i =>
      i = { trace_ok, spec_sections_ok, has_matching_open_issue, api_failed } ⦄ := by
  simp [workflow.requirements_trace_daily.daily_input.DailyInput.new]

@[step]
theorem daily_action_mutates_issue_spec
    (a : workflow.requirements_trace_daily.issue_action.IssueAction) :
    workflow.requirements_trace_daily.issue_action.IssueAction.mutates_issue a ⦃ b =>
      b = true ↔
        a = workflow.requirements_trace_daily.issue_action.IssueAction.OpenIssue ∨
        a = workflow.requirements_trace_daily.issue_action.IssueAction.UpdateIssue ∨
        a = workflow.requirements_trace_daily.issue_action.IssueAction.CloseIssue ⦄ := by
  cases a <;> simp [workflow.requirements_trace_daily.issue_action.IssueAction.mutates_issue]

@[step]
theorem daily_action_exits_cleanly_spec
    (a : workflow.requirements_trace_daily.issue_action.IssueAction) :
    workflow.requirements_trace_daily.issue_action.IssueAction.exits_cleanly a ⦃ b =>
      b = true ↔
        a = workflow.requirements_trace_daily.issue_action.IssueAction.NoOp ∨
        a = workflow.requirements_trace_daily.issue_action.IssueAction.CloseIssue ⦄ := by
  cases a <;> simp [workflow.requirements_trace_daily.issue_action.IssueAction.exits_cleanly]

theorem contains_bytes_loop_spec
    (body pattern : Slice Std.U8) (limit index : Std.Usize)
    (hlim : limit.val = body.val.length - pattern.val.length + 1)
    (hlen : pattern.val.length ≤ body.val.length)
    (hidx : index.val ≤ limit.val)
    (hpre : ∀ j, j < index.val → ¬ Gate.HoldsAt body.val j pattern.val) :
    workflow.requirements_trace_daily.decide.contains_bytes_loop body pattern limit index ⦃ b =>
      b = true ↔ ∃ pos, Gate.HoldsAt body.val pos pattern.val ⦄ := by
  unfold workflow.requirements_trace_daily.decide.contains_bytes_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => limit.val - i.val)
    (fun (i : Std.Usize) => i.val ≤ limit.val ∧ ∀ j, j < i.val → ¬ Gate.HoldsAt body.val j pattern.val)
  · rintro i ⟨hi, hipre⟩
    unfold workflow.requirements_trace_daily.decide.contains_bytes_loop.body
    split
    · rename_i hlt
      have hholds := Gate.holds_at_exact_spec body i pattern
      step with hholds as ⟨ b, hb ⟩
      split
      · rename_i hbt
        simp only [WP.spec_ok, true_iff]
        exact ⟨i.val, hb.mp hbt⟩
      · rename_i hbf
        have hnot : ¬ Gate.HoldsAt body.val i.val pattern.val := fun hh => hbf (hb.mpr hh)
        step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro j hj
        by_cases hji : j < i.val
        · exact hipre j hji
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          exact hnot
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨pos, hpos⟩
      have hbound : pos + pattern.val.length ≤ body.val.length := by
        simpa [Gate.HoldsAt, Gate.HoldsRangeAt] using hpos.2.2.1
      have hpos_lt : pos < i.val := by scalar_tac
      exact hipre pos hpos_lt hpos
  · exact ⟨hidx, hpre⟩

@[step]
theorem contains_bytes_spec (body pattern : Slice Std.U8) :
    workflow.requirements_trace_daily.decide.contains_bytes body pattern ⦃ b =>
      b = true ↔ ∃ pos, Gate.HoldsAt body.val pos pattern.val ⦄ := by
  unfold workflow.requirements_trace_daily.decide.contains_bytes
  step as ⟨ hempty, hhempty ⟩
  split
  · rename_i hempty_t
    simp only [WP.spec_ok, true_iff]
    have hplen : pattern.val.length = 0 := by scalar_tac
    refine ⟨0, ?_⟩
    simp [Gate.HoldsAt, Gate.HoldsRangeAt, hplen]
  · rename_i hempty_f
    have hppos : 0 < pattern.val.length := by scalar_tac
    split
    · rename_i hshort
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨pos, hpos⟩
      have hbound : pos + pattern.val.length ≤ body.val.length := by
        simpa [Gate.HoldsAt, Gate.HoldsRangeAt] using hpos.2.2.1
      scalar_tac
    · rename_i hge
      have hlen : pattern.val.length ≤ body.val.length := by scalar_tac
      step as ⟨ diff, hdiff ⟩
      step as ⟨ limit, hlimit ⟩
      exact contains_bytes_loop_spec body pattern limit 0#usize (by scalar_tac) hlen (by scalar_tac)
        (by intro j hj; exact absurd hj (Nat.not_lt_zero j))

/-- 固有識別マーカー `<!-- fraktory:requirements-trace-daily -->` を本文に含む issue だけを管理対象と判定する。
無関係な issue（マーカーなし）は決して管理対象にならない。

Quint: `models/tooling/workflow_ops.qnt` の `dailyUnrelatedIssueNeverManaged` -/
@[step]
theorem dailyUnrelatedIssueNeverManaged (body : Slice Std.U8) :
    workflow.requirements_trace_daily.decide.is_managed_issue body ⦃ b =>
      b = true ↔ ∃ pos, Gate.HoldsAt body.val pos ManagedIssueMarkerBytes ⦄ := by
  unfold workflow.requirements_trace_daily.decide.is_managed_issue
  rw [← managed_issue_marker_bytes]
  exact contains_bytes_spec body workflow.requirements_trace_daily.decide.MANAGED_ISSUE_MARKER

/-- GitHub API 失敗時は Fail Closed で `FailApiError` を返し、issue を一切変更しない。

Quint: `models/tooling/workflow_ops.qnt` の `dailyApiErrorFailsClosed` -/
@[step]
theorem dailyApiErrorFailsClosed
    (input : workflow.requirements_trace_daily.daily_input.DailyInput)
    (hapi : input.api_failed = true) :
    workflow.requirements_trace_daily.decide.decide input ⦃ a =>
      a = workflow.requirements_trace_daily.issue_action.IssueAction.FailApiError ⦄ := by
  unfold workflow.requirements_trace_daily.decide.decide
  rw [hapi]
  simp

/-- 両検査成功かつ管理対象 open issue なしの正常時は `NoOp` を返し、絶対に誤起票・更新・クローズしない。

Quint: `models/tooling/workflow_ops.qnt` の `dailyHealthyWithoutIssueIsNoOp` -/
@[step]
theorem dailyHealthyWithoutIssueIsNoOp
    (input : workflow.requirements_trace_daily.daily_input.DailyInput)
    (hapi : input.api_failed = false)
    (htrace : input.trace_ok = true)
    (hspec : input.spec_sections_ok = true)
    (hnone : input.has_matching_open_issue = false) :
    workflow.requirements_trace_daily.decide.decide input ⦃ a =>
      a = workflow.requirements_trace_daily.issue_action.IssueAction.NoOp ⦄ := by
  unfold workflow.requirements_trace_daily.decide.decide
  rw [hapi, htrace, hspec, hnone]
  simp

/-- 検査破綻時は既存の管理対象 open issue があれば `UpdateIssue`（重複起票禁止）、無ければ `OpenIssue` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `dailyFailureAvoidsDuplicateIssue` -/
@[step]
theorem dailyFailureAvoidsDuplicateIssue
    (input : workflow.requirements_trace_daily.daily_input.DailyInput)
    (hapi : input.api_failed = false)
    (hfail : input.trace_ok = false ∨ input.spec_sections_ok = false) :
    workflow.requirements_trace_daily.decide.decide input ⦃ a =>
      (input.has_matching_open_issue = true →
        a = workflow.requirements_trace_daily.issue_action.IssueAction.UpdateIssue) ∧
      (input.has_matching_open_issue = false →
        a = workflow.requirements_trace_daily.issue_action.IssueAction.OpenIssue) ⦄ := by
  unfold workflow.requirements_trace_daily.decide.decide
  rw [hapi]
  cases hfail with
  | inl ht =>
    rw [ht]
    cases input.has_matching_open_issue <;> simp
  | inr hs =>
    rw [hs]
    cases input.trace_ok <;> cases input.has_matching_open_issue <;> simp

/-- 両検査成功かつ管理対象 open issue ありの回復時は `CloseIssue` を返す。

Quint: `models/tooling/workflow_ops.qnt` の `dailyRecoveryClosesExisting` -/
@[step]
theorem dailyRecoveryClosesExisting
    (input : workflow.requirements_trace_daily.daily_input.DailyInput)
    (hapi : input.api_failed = false)
    (htrace : input.trace_ok = true)
    (hspec : input.spec_sections_ok = true)
    (hopen : input.has_matching_open_issue = true) :
    workflow.requirements_trace_daily.decide.decide input ⦃ a =>
      a = workflow.requirements_trace_daily.issue_action.IssueAction.CloseIssue ⦄ := by
  unfold workflow.requirements_trace_daily.decide.decide
  rw [hapi, htrace, hspec, hopen]
  simp

/-! ### Wave 6: CI check 強化・concurrency・1-running + 1-pending・第 1 親検証・80% マージン（#148） -/

/-- `lines` の範囲 `[s, e)` が改行区切りの 1 行として `target` とバイト列完全一致すること。 -/
def LineEquals (lines : List Std.U8) (s e : Nat) (target : List Std.U8) : Prop :=
  Gate.IsLineEnd lines s e ∧ e - s = target.length ∧
    ∀ k (hk : k < target.length), ∃ (hl : s + k < lines.length), lines[s + k]'hl = target[k]'hk

/-- `lines` が改行区切りの厳密な 1 行として `target` を含むこと。 -/
def ContainsLine (lines target : List Std.U8) : Prop :=
  ∃ s e, (s = 0 ∨ ∃ (hp : s - 1 < lines.length), lines[s - 1]'hp = 10#u8) ∧
    s < lines.length ∧ LineEquals lines s e target

private def ContainsLineBefore (lines target : List Std.U8) (limit : Nat) : Prop :=
  ∃ s e, s < limit ∧ (s = 0 ∨ ∃ (hp : s - 1 < lines.length), lines[s - 1]'hp = 10#u8) ∧
    s < lines.length ∧ LineEquals lines s e target

private theorem is_line_end_unique (lines : List Std.U8) (s e1 e2 : Nat)
    (h1 : Gate.IsLineEnd lines s e1) (h2 : Gate.IsLineEnd lines s e2) : e1 = e2 := by
  by_cases hlt1 : e1 < e2
  · have he1lt : e1 < lines.length := Nat.lt_of_lt_of_le hlt1 h2.2.1
    have hnl : lines[e1]'he1lt = 10#u8 := h1.2.2.2 he1lt
    have hne : lines[e1]'he1lt ≠ 10#u8 := h2.2.2.1 e1 he1lt h1.1 hlt1
    exact False.elim (hne hnl)
  · by_cases hlt2 : e2 < e1
    · have he2lt : e2 < lines.length := Nat.lt_of_lt_of_le hlt2 h1.2.1
      have hnl : lines[e2]'he2lt = 10#u8 := h2.2.2.2 he2lt
      have hne : lines[e2]'he2lt ≠ 10#u8 := h1.2.2.1 e2 he2lt h2.1 hlt2
      exact False.elim (hne hnl)
    · exact Nat.le_antisymm (Nat.le_of_not_lt hlt2) (Nat.le_of_not_lt hlt1)

private theorem equal_range_loop_exact_spec (text : Slice Std.U8) (start : Std.Usize) (expected : Slice Std.U8)
    (index : Std.Usize) (hfit : start.val + expected.length ≤ text.length) (hi : index.val ≤ expected.length)
    (hpre : ∀ k, k < index.val → ∃ (ht : start.val + k < text.length) (he : k < expected.length),
      text.val[start.val + k]'ht = expected.val[k]'he) :
    workflow.checkout.equal_range_loop text start expected index ⦃ b =>
      b = true ↔ ∀ k (hk : k < expected.length), ∃ (ht : start.val + k < text.length),
        text.val[start.val + k]'ht = expected.val[k]'hk ⦄ := by
  unfold workflow.checkout.equal_range_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => expected.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ expected.length ∧
      ∀ k, k < i.val → ∃ (ht : start.val + k < text.length) (he : k < expected.length),
        text.val[start.val + k]'ht = expected.val[k]'he)
  · rintro i ⟨hi', hipre⟩
    unfold workflow.checkout.equal_range_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ i1, hi1 ⟩
      step as ⟨ x, hx ⟩
      step as ⟨ y, hy ⟩
      split
      · rename_i hne
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hall
        have ⟨ht, heq⟩ := hall i.val (by scalar_tac)
        have hx' : x = text.val[start.val + i.val]'ht := by
          simpa [hi1] using hx
        have hxy : x = y := by rw [hx', heq, ← hy]
        simp [hxy] at hne
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi'1 ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro k hk
        by_cases hki : k < i.val
        · exact hipre k hki
        · have hkeq : k = i.val := by scalar_tac
          subst hkeq
          refine ⟨by scalar_tac, by scalar_tac, ?_⟩
          have hx' : text.val[start.val + i.val]'(by scalar_tac) = x := by
            simpa [hi1] using hx.symm
          rw [hx', hxy', ← hy]
    · rename_i hge
      have hil : i.val = expected.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      intro k hk
      have ⟨ht, _, heq⟩ := hipre k (by scalar_tac)
      exact ⟨ht, heq⟩
  · exact ⟨hi, hpre⟩

private theorem equal_range_exact_spec (text : Slice Std.U8) (start «end» : Std.Usize) (expected : Slice Std.U8) :
    workflow.checkout.equal_range text start «end» expected ⦃ b =>
      b = true ↔ start.val ≤ «end».val ∧ «end».val ≤ text.length ∧ «end».val - start.val = expected.length ∧
        ∀ k (hk : k < expected.length), ∃ (ht : start.val + k < text.length),
          text.val[start.val + k]'ht = expected.val[k]'hk ⦄ := by
  unfold workflow.checkout.equal_range
  dsimp only
  split
  · rename_i hgt1
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro h
    exact absurd h.1 (by scalar_tac)
  · rename_i hle1
    split
    · rename_i hgt2
      simp only [WP.spec_ok, reduceCtorEq, false_iff]
      intro h
      exact absurd h.2.1 (by scalar_tac)
    · rename_i hle2
      step as ⟨ diff, hdiff ⟩
      split
      · rename_i hne_len
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro h
        have hlen_eq : diff = expected.len := by
          apply UScalar.eq_of_val_eq
          have h1 : diff.val = expected.length := by rw [hdiff]; exact h.2.2.1
          simpa [Slice.len] using h1
        simp [hlen_eq] at hne_len
      · rename_i hlen
        have hdiff_eq : «end».val - start.val = expected.length := by
          simp only [bne_iff_ne, ne_eq, not_not] at hlen
          have h1 := congrArg UScalar.val hlen
          scalar_tac
        have hfit : start.val + expected.length ≤ text.length := by scalar_tac
        step with (equal_range_loop_exact_spec text start expected 0#usize hfit (by simp)
          (fun _ hk => False.elim (Nat.not_lt_zero _ hk))) as ⟨ b, hb ⟩
        constructor
        · intro hbt
          exact ⟨by scalar_tac, by scalar_tac, hdiff_eq, hb.mp hbt⟩
        · intro h
          exact hb.mpr h.2.2.2

private theorem contains_line_loop_spec (lines target : Slice Std.U8) (start : Std.Usize)
    (hs : start.val ≤ lines.length)
    (hstart : start.val = 0 ∨ ∃ (hp : start.val - 1 < lines.length), lines.val[start.val - 1]'hp = 10#u8)
    (hnone : ¬ ContainsLineBefore lines.val target.val start.val) :
    workflow.checkout.contains_line_loop lines target start ⦃ b =>
      b = true ↔ ContainsLine lines.val target.val ⦄ := by
  unfold workflow.checkout.contains_line_loop
  apply loop.spec_decr_nat (fun (s : Std.Usize) => lines.length + 1 - s.val)
    (fun (s : Std.Usize) => s.val ≤ lines.length ∧
      (s.val = 0 ∨ ∃ (hp : s.val - 1 < lines.length), lines.val[s.val - 1]'hp = 10#u8) ∧
      ¬ ContainsLineBefore lines.val target.val s.val)
  · rintro s ⟨hs', hboundary, hnone'⟩
    unfold workflow.checkout.contains_line_loop.body
    dsimp only
    split
    · rename_i hlt
      step with (Gate.line_end_exact_spec lines s hs') as ⟨ e, he ⟩
      step with (equal_range_exact_spec lines s e target) as ⟨ b, hb ⟩
      split
      · rename_i hbt
        simp only [WP.spec_ok, true_iff]
        have ⟨_, _, hlen, hchars⟩ := hb.mp hbt
        exact ⟨s.val, e.val, hboundary, by scalar_tac, he, hlen, hchars⟩
      · rename_i hbf
        split
        · rename_i hege
          simp only [WP.spec_ok, reduceCtorEq, false_iff]
          rintro ⟨s', e', hbd', hs'lt, he', hlen', hchars'⟩
          by_cases hlt_s : s' < s.val
          · exact hnone' ⟨s', e', hlt_s, hbd', hs'lt, he', hlen', hchars'⟩
          · by_cases heq_s : s' = s.val
            · subst heq_s
              have he_eq : e' = e.val := is_line_end_unique lines.val s.val e' e.val he' he
              subst he_eq
              have hbt : b = true := hb.mpr ⟨he.1, he.2.1, hlen', hchars'⟩
              exact hbf hbt
            · have hs_gt : s.val < s' := Nat.lt_of_le_of_ne (Nat.le_of_not_lt hlt_s) (Ne.symm heq_s)
              rcases hbd' with hs0 | ⟨hp, hnl⟩
              · exact absurd hs0 (Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) hs_gt))
              · have hprev_lt : s' - 1 < e.val := by scalar_tac
                have hne : lines.val[s' - 1]'hp ≠ 10#u8 :=
                  he.2.2.1 (s' - 1) hp (Nat.le_sub_one_of_lt hs_gt) hprev_lt
                exact hne hnl
        · rename_i helen
          step as ⟨ s1, hs1 ⟩
          have hse : s.val ≤ e.val := he.1
          have helt : e.val < lines.length := by scalar_tac
          have hnl : lines.val[e.val]'helt = 10#u8 := he.2.2.2 helt
          refine ⟨by scalar_tac, Or.inr ⟨by scalar_tac, ?_⟩, ?_, by scalar_tac⟩
          · have hsub : s1.val - 1 = e.val := by scalar_tac
            simpa [hsub] using hnl
          · rintro ⟨s', e', hs'lt_s1, hbd', hs'lt, he', hlen', hchars'⟩
            by_cases hlt_s : s' < s.val
            · exact hnone' ⟨s', e', hlt_s, hbd', hs'lt, he', hlen', hchars'⟩
            · by_cases heq_s : s' = s.val
              · subst heq_s
                have he_eq : e' = e.val := is_line_end_unique lines.val s.val e' e.val he' he
                subst he_eq
                have hbt : b = true := hb.mpr ⟨he.1, he.2.1, hlen', hchars'⟩
                exact hbf hbt
              · have hs_gt : s.val < s' := Nat.lt_of_le_of_ne (Nat.le_of_not_lt hlt_s) (Ne.symm heq_s)
                rcases hbd' with hs0 | ⟨hp, hnl'⟩
                · exact absurd hs0 (Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) hs_gt))
                · have hs'lt_e1 : s' < e.val + 1 := by rw [← hs1]; exact hs'lt_s1
                  have hprev_lt : s' - 1 < e.val :=
                    Nat.sub_one_lt_of_le (Nat.lt_of_le_of_lt (Nat.zero_le _) hs_gt) (Nat.le_of_lt_succ hs'lt_e1)
                  have hne : lines.val[s' - 1]'hp ≠ 10#u8 :=
                    he.2.2.1 (s' - 1) hp (Nat.le_sub_one_of_lt hs_gt) hprev_lt
                  exact hne hnl'
    · rename_i hsge
      simp only [WP.spec_ok, reduceCtorEq, false_iff]
      rintro ⟨s', e', hbd', hs'lt, he', hlen', hchars'⟩
      exact hnone' ⟨s', e', by scalar_tac, hbd', hs'lt, he', hlen', hchars'⟩
  · exact ⟨hs, hstart, hnone⟩

@[step]
private theorem contains_line_spec (lines target : Slice Std.U8) :
    workflow.checkout.contains_line lines target ⦃ b =>
      b = true ↔ ContainsLine lines.val target.val ⦄ :=
  contains_line_loop_spec lines target 0#usize (by simp) (Or.inl rfl)
    (by rintro ⟨s, _, hlt, _⟩; exact Nat.not_lt_zero s hlt)

/-- 2 つのスライス区間 `left[ls..le)` と `right[rs..re)` のバイト列が等しい。 -/
private def RangesEqual (left : List Std.U8) (ls le : Nat) (right : List Std.U8) (rs re : Nat) : Prop :=
  ls ≤ le ∧ le ≤ left.length ∧ rs ≤ re ∧ re ≤ right.length ∧ le - ls = re - rs ∧
    ∀ k (_hk : k < le - ls), ∃ (hl : ls + k < left.length) (hr : rs + k < right.length),
      left[ls + k]'hl = right[rs + k]'hr

private theorem equal_ranges_loop_exact_spec (left : Slice Std.U8) (left_start : Std.Usize)
    (right : Slice Std.U8) (right_start len index : Std.Usize)
    (hl : left_start.val + len.val ≤ left.length) (hr : right_start.val + len.val ≤ right.length)
    (hi : index.val ≤ len.val)
    (hpre : ∀ k (_hk : k < index.val), ∃ (hlk : left_start.val + k < left.length)
      (hrk : right_start.val + k < right.length), left.val[left_start.val + k]'hlk = right.val[right_start.val + k]'hrk) :
    workflow.checkout.equal_ranges_loop left left_start right right_start len index ⦃ b =>
      b = true ↔ ∀ k (_hk : k < len.val), ∃ (hlk : left_start.val + k < left.length)
        (hrk : right_start.val + k < right.length), left.val[left_start.val + k]'hlk = right.val[right_start.val + k]'hrk ⦄ := by
  unfold workflow.checkout.equal_ranges_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => len.val - i.val)
    (fun (i : Std.Usize) => i.val ≤ len.val ∧
      ∀ k (_hk : k < i.val), ∃ (hlk : left_start.val + k < left.length)
        (hrk : right_start.val + k < right.length), left.val[left_start.val + k]'hlk = right.val[right_start.val + k]'hrk)
  · rintro i ⟨hi', hipre⟩
    unfold workflow.checkout.equal_ranges_loop.body
    split
    · rename_i hlt
      step as ⟨ li, hli ⟩
      step as ⟨ x, hx ⟩
      step as ⟨ ri, hri ⟩
      step as ⟨ y, hy ⟩
      split
      · rename_i hne
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hall
        have ⟨hlk, hrk, heq⟩ := hall i.val (by scalar_tac)
        have hx' : left.val[left_start.val + i.val]'hlk = x := by
          simpa [hli] using hx.symm
        have hy' : right.val[right_start.val + i.val]'hrk = y := by
          simpa [hri] using hy.symm
        have hxy : x = y := by rw [← hx', ← hy', heq]
        simp [hxy] at hne
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi'1 ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro k hk
        by_cases hki : k < i.val
        · exact hipre k hki
        · have hkeq : k = i.val := by scalar_tac
          subst hkeq
          refine ⟨by scalar_tac, by scalar_tac, ?_⟩
          have hx' : left.val[left_start.val + i.val]'(by scalar_tac) = x := by
            simpa [hli] using hx.symm
          have hy' : right.val[right_start.val + i.val]'(by scalar_tac) = y := by
            simpa [hri] using hy.symm
          rw [hx', hxy', ← hy']
    · rename_i hge
      have hil : i.val = len.val := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      intro k hk
      exact hipre k (by scalar_tac)
  · exact ⟨hi, hpre⟩

private theorem equal_ranges_exact_spec (left : Slice Std.U8) (left_start left_end : Std.Usize)
    (right : Slice Std.U8) (right_start right_end : Std.Usize) :
    workflow.checkout.equal_ranges left left_start left_end right right_start right_end ⦃ b =>
      b = true ↔ RangesEqual left.val left_start.val left_end.val right.val right_start.val right_end.val ⦄ := by
  unfold workflow.checkout.equal_ranges RangesEqual
  dsimp only
  split
  · rename_i hgt1
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro h
    exact absurd h.1 (by scalar_tac)
  · rename_i hle1
    split
    · rename_i hgt2
      simp only [WP.spec_ok, reduceCtorEq, false_iff]
      intro h
      exact absurd h.2.1 (by scalar_tac)
    · rename_i hle2
      split
      · rename_i hgt3
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro h
        exact absurd h.2.2.1 (by scalar_tac)
      · rename_i hle3
        split
        · rename_i hgt4
          simp only [WP.spec_ok, reduceCtorEq, false_iff]
          intro h
          exact absurd h.2.2.2.1 (by scalar_tac)
        · rename_i hle4
          step as ⟨ len, hlen ⟩
          step as ⟨ rlen, hrlen ⟩
          split
          · rename_i hne_len
            simp only [WP.spec_ok, reduceCtorEq, false_iff]
            intro h
            have heq_len : rlen = len := by
              apply UScalar.eq_of_val_eq
              have h1 : len.val = left_end.val - left_start.val := hlen
              have h2 : rlen.val = right_end.val - right_start.val := hrlen
              have h3 : left_end.val - left_start.val = right_end.val - right_start.val := h.2.2.2.2.1
              scalar_tac
            simp [heq_len] at hne_len
          · rename_i heq_len
            have hlen_eq : left_end.val - left_start.val = right_end.val - right_start.val := by
              simp only [bne_iff_ne, ne_eq, not_not] at heq_len
              have h1 := congrArg UScalar.val heq_len
              scalar_tac
            have hlfit : left_start.val + len.val ≤ left.length := by scalar_tac
            have hrfit : right_start.val + len.val ≤ right.length := by scalar_tac
            step with (equal_ranges_loop_exact_spec left left_start right right_start len 0#usize hlfit hrfit (by simp)
              (fun _ hk => False.elim (Nat.not_lt_zero _ hk))) as ⟨ b, hb ⟩
            constructor
            · intro hbt
              refine ⟨by scalar_tac, by scalar_tac, by scalar_tac, by scalar_tac, hlen_eq, ?_⟩
              intro k hk
              exact (hb.mp hbt) k (by scalar_tac)
            · intro h
              apply hb.mpr
              intro k hk
              exact h.2.2.2.2.2 k (by scalar_tac)

/-- `base_matches` は panic せず、第 1 親の範囲が空でなく（`field_start < field_end`）、かつ `base` に直接一致するか
`base_first_parents` が空でなくその先頭行が第 1 親に一致しさらに `base` が `base_first_parents` の行として含まれるとき、
またそのときに限り `true` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `testMergeNeedsBaseThenHead`・`matchingTestMergePasses`（第 1 親判定） -/
theorem baseMatchesRequiresExactOrFirstParentChain (header : Slice Std.U8) (field_start field_end : Std.Usize)
    (base base_first_parents : Slice Std.U8) :
    workflow.checkout.base_matches header field_start field_end base base_first_parents ⦃ b =>
      b = true ↔ field_start.val < field_end.val ∧
        ((field_start.val ≤ field_end.val ∧ field_end.val ≤ header.length ∧
            field_end.val - field_start.val = base.length ∧
            ∀ k (hk : k < base.length), ∃ (ht : field_start.val + k < header.length),
              header.val[field_start.val + k]'ht = base.val[k]'hk) ∨
          (base_first_parents.length ≠ 0 ∧
            ∃ first_end, Gate.IsLineEnd base_first_parents.val 0 first_end ∧
              RangesEqual header.val field_start.val field_end.val base_first_parents.val 0 first_end ∧
              ContainsLine base_first_parents.val base.val)) ⦄ := by
  unfold workflow.checkout.base_matches
  split
  · rename_i hge
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro h
    exact absurd h.1 (by scalar_tac)
  · rename_i hlt
    have hlt' : field_start.val < field_end.val := by scalar_tac
    step with (equal_range_exact_spec header field_start field_end base) as ⟨ b0, hb0 ⟩
    split
    · rename_i hb0t
      simp only [WP.spec_ok, true_iff]
      exact ⟨hlt', Or.inl (hb0.mp hb0t)⟩
    · rename_i hb0f
      have hnot_exact : ¬ (field_start.val ≤ field_end.val ∧ field_end.val ≤ header.length ∧
          field_end.val - field_start.val = base.length ∧
          ∀ k (hk : k < base.length), ∃ (ht : field_start.val + k < header.length),
            header.val[field_start.val + k]'ht = base.val[k]'hk) :=
        fun h => hb0f (hb0.mpr h)
      step as ⟨ b1, hb1 ⟩
      split
      · rename_i hb1t
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro h
        rcases h.2 with hexact | ⟨hne, _⟩
        · exact hnot_exact hexact
        · exact hne (by scalar_tac)
      · rename_i hb1f
        have hbfp_ne : base_first_parents.length ≠ 0 := by scalar_tac
        step with (Gate.line_end_exact_spec base_first_parents 0#usize (by simp)) as ⟨ first_end, hfe ⟩
        step with (equal_ranges_exact_spec header field_start field_end base_first_parents 0#usize first_end) as ⟨ b2, hb2 ⟩
        split
        · rename_i hb2t
          step with (contains_line_spec base_first_parents base) as ⟨ b3, hb3 ⟩
          constructor
          · intro hb3t
            exact ⟨hlt', Or.inr ⟨hbfp_ne, first_end.val, hfe, hb2.mp hb2t, hb3.mp hb3t⟩⟩
          · intro h
            rcases h.2 with hexact | ⟨_, _, _, _, hcl⟩
            · exact absurd hexact hnot_exact
            · exact hb3.mpr hcl
        · rename_i hb2f
          simp only [WP.spec_ok, reduceCtorEq, false_iff]
          intro h
          rcases h.2 with hexact | ⟨_, fe', hfe', hreq, _⟩
          · exact hnot_exact hexact
          · have hfe_eq : fe' = first_end.val := is_line_end_unique base_first_parents.val 0 fe' first_end.val hfe' hfe
            subst hfe_eq
            exact hb2f (hb2.mpr hreq)

/-- `merge_group_first_parent` は panic せず、base と head がどちらも空でなく checkout が head と一致し、かつ `first_parents` の改行区切り行として `base` が含まれるとき、またそのときに限り `true` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `groupFirstParentNeedsBaseInChain` -/
theorem groupFirstParentNeedsBaseInChain (checkout base head first_parents : Slice Std.U8) :
    workflow.checkout.merge_group_first_parent checkout base head first_parents ⦃ b =>
      b = true ↔ base.length ≠ 0 ∧ head.length ≠ 0 ∧ checkout.val = head.val ∧
        ContainsLine first_parents.val base.val ⦄ := by
  unfold workflow.checkout.merge_group_first_parent
  step as ⟨ b0, hb0 ⟩
  split
  · rename_i hb0t
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro h
    exact h.1 (by scalar_tac)
  · rename_i hne0
    step with groupHeadNeedsSameCommit as ⟨ b1, hb1 ⟩
    split
    · rename_i hb1t
      step as ⟨ b2, hb2 ⟩
      have hgh := hb1.mp hb1t
      have hbase_ne : base.length ≠ 0 := by scalar_tac
      constructor
      · intro hb2t
        exact ⟨hbase_ne, hgh.1, hgh.2, hb2.mp hb2t⟩
      · intro h
        exact hb2.mpr h.2.2.2
    · rename_i hb1f
      simp only [WP.spec_ok, reduceCtorEq, false_iff]
      intro h
      exact hb1f (hb1.mpr ⟨h.2.1, h.2.2.1⟩)

private def PullRequestBytes : List Std.U8 :=
  [112#u8, 117#u8, 108#u8, 108#u8, 95#u8, 114#u8, 101#u8, 113#u8, 117#u8, 101#u8, 115#u8, 116#u8]

private def SynchronizeBytes : List Std.U8 :=
  [115#u8, 121#u8, 110#u8, 99#u8, 104#u8, 114#u8, 111#u8, 110#u8, 105#u8, 122#u8, 101#u8]

/-- `pull_request` の 12 バイト（ASCII）。 -/
def PullRequestEvent (event : Slice Std.U8) : Prop := event.val = PullRequestBytes

/-- `synchronize` の 11 バイト（ASCII）。 -/
def SynchronizeAction (action : Slice Std.U8) : Prop := action.val = SynchronizeBytes

/-- `main-pr-ci.yml`: `merge_group` は `action` や `run_attempt` に関わらず必ず `MainPrCiMergeGroup` に入り、`cancel-in-progress = false`。

Quint: `models/tooling/workflow_ci.qnt` の `mainPrCiMergeGroupNeverCancels` -/
theorem mainPrCiMergeGroupNeverCancels (event action : Slice Std.U8) (run_attempt : Std.U32)
    (hmg : MergeGroup event) :
    workflow.ci_check.decide.decide_main_pr_ci_concurrency event action run_attempt ⦃ d =>
      d.group = workflow.ci_check.concurrency_group_kind.ConcurrencyGroupKind.MainPrCiMergeGroup ∧
      d.cancel_in_progress = false ⦄ := by
  unfold workflow.ci_check.decide.decide_main_pr_ci_concurrency
    workflow.ci_check.concurrency_decision.ConcurrencyDecision.new
  step as ⟨ s, hs ⟩
  step as ⟨ is_pr, his_pr ⟩
  have hnot_pr : is_pr = false := by
    cases h : is_pr
    · rfl
    · exfalso
      have h1 : event.val = s.val := his_pr.mp h
      rw [hmg] at h1
      have h2 : MergeGroupBytes ≠ s.val := by
        rw [hs]
        decide
      exact h2 h1
  rw [hnot_pr]
  simp only [Bool.false_eq_true, ↓reduceIte, bind_ok]
  step as ⟨ s1, hs1 ⟩
  step as ⟨ b, hb ⟩
  have hbm : b = true := by
    apply hb.mpr
    rw [hmg, hs1]
    rfl
  rw [hbm]
  simp only [↓reduceIte, bind_ok, WP.spec_ok, and_self]

/-- `main-pr-ci.yml`: `cancel-in-progress` は `pull_request` かつ `synchronize` のときだけ `true`。

Quint: `models/tooling/workflow_ci.qnt` の `mainPrCiCancelOnlyOnPrSynchronize` -/
theorem mainPrCiCancelOnlyOnPrSynchronize (event action : Slice Std.U8) (run_attempt : Std.U32) :
    workflow.ci_check.decide.decide_main_pr_ci_concurrency event action run_attempt ⦃ d =>
      d.cancel_in_progress = true ↔ PullRequestEvent event ∧ SynchronizeAction action ⦄ := by
  unfold workflow.ci_check.decide.decide_main_pr_ci_concurrency
    workflow.ci_check.concurrency_decision.ConcurrencyDecision.new
    PullRequestEvent SynchronizeAction
  step as ⟨ s, hs ⟩
  step as ⟨ is_pr, his_pr ⟩
  cases hpr : is_pr
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok]
    step as ⟨ s1, _ ⟩
    step as ⟨ b, _ ⟩
    cases b <;> simp only [↓reduceIte, Bool.false_eq_true, bind_ok, WP.spec_ok, false_iff, not_and]
    · intro hev _
      have htrue : is_pr = true := his_pr.mpr (by rw [hev, hs]; rfl)
      rw [hpr] at htrue
      exact Bool.noConfusion htrue
    · intro hev _
      have htrue : is_pr = true := his_pr.mpr (by rw [hev, hs]; rfl)
      rw [hpr] at htrue
      exact Bool.noConfusion htrue
  · simp only [↓reduceIte]
    step as ⟨ s_sync, hs_sync ⟩
    step as ⟨ cancel, hcancel ⟩
    step as ⟨ s1, _ ⟩
    step as ⟨ b, _ ⟩
    have hev : event.val = PullRequestBytes := by
      have h1 := his_pr.mp hpr
      rw [h1, hs]
      rfl
    have hact : cancel = true ↔ action.val = SynchronizeBytes := by
      constructor
      · intro hc
        have h1 := hcancel.mp hc
        rw [h1, hs_sync]
        rfl
      · intro ha
        apply hcancel.mpr
        rw [ha, hs_sync]
        rfl
    cases b
    · simp only [Bool.false_eq_true, ↓reduceIte]
      split <;> simp only [bind_ok, WP.spec_ok, hact, hev, true_and]
    · simp only [↓reduceIte, bind_ok, WP.spec_ok, hact, hev, true_and]

/-- `ci.yml`: 他ワークフロー（`workflow_call` 等、`workflow_is_ci = false`）からは必ず `CiIsolatedRun` かつ `cancel-in-progress = false` で干渉しない。

Quint: `models/tooling/workflow_ci.qnt` の `ciWorkflowCallNeverInterferes` -/
theorem ciWorkflowCallNeverInterferes (event action : Slice Std.U8) (ref_is_main : Bool) (run_attempt : Std.U32) :
    workflow.ci_check.decide.decide_ci_concurrency false event ref_is_main action run_attempt ⦃ d =>
      d.group = workflow.ci_check.concurrency_group_kind.ConcurrencyGroupKind.CiIsolatedRun ∧
      d.cancel_in_progress = false ⦄ := by
  unfold workflow.ci_check.decide.decide_ci_concurrency
    workflow.ci_check.concurrency_decision.ConcurrencyDecision.new
  simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok, and_self]

/-- `ci.yml` `ci-push-main`（GitHub Actions 1-running + 1-pending 仕様）:
実行中の先頭 1 本（`state.running = some r`）は新しい push が到着しても決してキャンセルされず、最新 1 本が `pending` に入る。

Quint: `models/tooling/workflow_ci.qnt` の `ciPushMainNeverCancelsRunning` -/
theorem ciPushMainNeverCancelsRunning
    (state : workflow.ci_check.push_main_queue_state.PushMainQueueState)
    (r incoming : Std.U32) (hrun : state.running = some r) :
    workflow.ci_check.decide.enqueue_push_main state incoming ⦃ next =>
      next.running = some r ∧ next.pending = some incoming ⦄ := by
  unfold workflow.ci_check.decide.enqueue_push_main
    workflow.ci_check.push_main_queue_state.PushMainQueueState.new
  rw [hrun]
  cases state.pending
  · simp only [WP.spec_ok, and_self]
  · by_cases hlt : state.replaced_count < core.num.U32.MAX
    · simp only [hlt, ↓reduceIte]
      have hlt_nat : state.replaced_count.val < Std.U32.max := by
        have h : state.replaced_count.val < 4294967295 := by simpa [core.num.U32.MAX, Std.U32.rMax] using hlt
        scalar_tac
      step*
    · simp only [hlt, ↓reduceIte, bind_ok, WP.spec_ok, and_self]

/-- `ci.yml` `ci-push-main`（GitHub Actions 1-running + 1-pending 仕様）:
実行中 1 本かつ待機中 1 本のときに 3 本目の push が到着すると、先頭 1 本は維持され、中間の pending が置換されて `replaced_count` が 1 増える。

Quint: `models/tooling/workflow_ci.qnt` の `ciPushMainReplacesPendingOnThirdPush` -/
theorem ciPushMainReplacesPendingOnThirdPush
    (state : workflow.ci_check.push_main_queue_state.PushMainQueueState)
    (r p incoming : Std.U32)
    (hrun : state.running = some r) (hpend : state.pending = some p)
    (hlt : state.replaced_count.val < Std.U32.max) :
    workflow.ci_check.decide.enqueue_push_main state incoming ⦃ next =>
      next.running = some r ∧ next.pending = some incoming ∧
      next.replaced_count.val = state.replaced_count.val + 1 ⦄ := by
  unfold workflow.ci_check.decide.enqueue_push_main
    workflow.ci_check.push_main_queue_state.PushMainQueueState.new
  rw [hrun, hpend]
  have hlt' : state.replaced_count < core.num.U32.MAX := by
    have h : state.replaced_count.val < 4294967295 := by scalar_tac
    simpa [core.num.U32.MAX, Std.U32.rMax] using h
  simp only [hlt', ↓reduceIte]
  step*

/-- `ci-push-main` の実行完了時は待機中の run を `running` に昇格させ `pending` を空にする。 -/
theorem ciFinishPushMainPromotesPending
    (state : workflow.ci_check.push_main_queue_state.PushMainQueueState) :
    workflow.ci_check.decide.finish_push_main state ⦃ next =>
      next.running = state.pending ∧ next.pending = none ∧ next.replaced_count = state.replaced_count ⦄ := by
  unfold workflow.ci_check.decide.finish_push_main
    workflow.ci_check.push_main_queue_state.PushMainQueueState.new
  simp only [WP.spec_ok, and_self]

/-- `syn-check-guard`: `syn-check:` 抑制コメントを検知した場合は無条件で `SuppressionForbidden` を返し通過させない。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckSuppressionAlwaysFails` -/
theorem synCheckSuppressionAlwaysFails
    (plan : workflow.ci_check.syn_check_base_plan.SynCheckBasePlan)
    (base_commit_exists base_script_exists : Bool)
    (base_violations head_violations : Std.U32) :
    workflow.ci_check.decide.decide_syn_check_guard
      true plan base_commit_exists base_script_exists base_violations head_violations ⦃ v =>
      v = workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.SuppressionForbidden ∧
      workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.passes v = ok false ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_guard
    workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.passes
  simp only [↓reduceIte, WP.spec_ok, and_self]

/-- `syn-check-guard`: `pull_request` / `merge_group` 等で base が欠落（`MissingBase`）した場合は Fail Closed で通過させない。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckPrAndMergeGroupRequireBase` -/
theorem synCheckPrAndMergeGroupRequireBase
    (base_commit_exists base_script_exists : Bool)
    (base_violations : Std.U32) :
    workflow.ci_check.decide.decide_syn_check_guard
      false workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.MissingBase
      base_commit_exists base_script_exists base_violations 0#u32 ⦃ v =>
      v = workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.MissingBase ∧
      workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.passes v = ok false ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_guard
    workflow.ci_check.syn_check_guard_verdict.SynCheckGuardVerdict.passes
  have h0 : ¬ (0#u32 > 0#u32) := by scalar_tac
  simp only [Bool.false_eq_true, h0, ↓reduceIte, WP.spec_ok, and_self]

/-- `elapsed_seconds` は panic せず、`finished_at ≥ started_at` なら差を、逆転時は 0 を返す。 -/
theorem elapsed_seconds_spec (started_at finished_at : Std.U64) :
    workflow.ci_check.decide.elapsed_seconds started_at finished_at ⦃ r =>
      (finished_at.val ≥ started_at.val → r.val = finished_at.val - started_at.val) ∧
      (finished_at.val < started_at.val → r.val = 0) ⦄ := by
  unfold workflow.ci_check.decide.elapsed_seconds
  split
  · rename_i hge
    step as ⟨ d, hd ⟩
    exact ⟨fun _ => hd, fun hlt => absurd hge (by scalar_tac)⟩
  · rename_i hlt
    simp only [WP.spec_ok]
    exact ⟨fun hge => absurd hge (by scalar_tac), fun _ => rfl⟩

/-- 80% タイムアウト枠マージン警告: `0 < timeout_minutes` かつオーバーフローしない範囲で、経過秒数が `timeout_minutes * 48` 秒（80%）を厳密に超えた場合だけ `true` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `timeMarginExceedsOnlyAboveEightyPercent` -/
theorem timeMarginExceedsOnlyAboveEightyPercent (elapsed_secs timeout_minutes : Std.U64)
    (hpos : 0 < timeout_minutes.val) (hbound : timeout_minutes.val ≤ Std.U64.rMax / 48) :
    workflow.ci_check.decide.exceeds_time_margin elapsed_secs timeout_minutes ⦃ b =>
      b = true ↔ elapsed_secs.val > timeout_minutes.val * 48 ⦄ := by
  unfold workflow.ci_check.decide.exceeds_time_margin
  have hne : ¬ (timeout_minutes = 0#u64) := by
    intro h0
    rw [h0] at hpos
    exact Nat.lt_irrefl 0 hpos
  simp only [hne, ↓reduceIte]
  step as ⟨ q, hq ⟩
  have hnot_gt : ¬ (timeout_minutes > q) := by
    have hqval : q.val = Std.U64.rMax / 48 := by
      simpa [core.num.U64.MAX] using hq
    intro hgt
    have hgt' : timeout_minutes.val > Std.U64.rMax / 48 := by
      rw [← hqval]
      exact hgt
    exact Nat.not_le_of_gt hgt' hbound
  simp only [hnot_gt, ↓reduceIte]
  have hmul_le : timeout_minutes.val * 48 ≤ Std.U64.rMax := by
    have h1 := Nat.mul_le_mul_right 48 hbound
    exact Nat.le_trans h1 (Nat.div_mul_le_self Std.U64.rMax 48)
  step as ⟨ limit, hlimit ⟩
  · have h : timeout_minutes.val * 48 ≤ 18446744073709551615 := by simpa [Std.U64.rMax] using hmul_le
    scalar_tac
  · rw [decide_eq_true_eq]
    change limit.val < elapsed_secs.val ↔ timeout_minutes.val * 48 < elapsed_secs.val
    rw [hlimit]

private def PushBytes : List Std.U8 :=
  [112#u8, 117#u8, 115#u8, 104#u8]

private def WorkflowDispatchBytes : List Std.U8 :=
  [119#u8, 111#u8, 114#u8, 107#u8, 102#u8, 108#u8, 111#u8, 119#u8, 95#u8, 100#u8, 105#u8, 115#u8, 112#u8, 97#u8,
    116#u8, 99#u8, 104#u8]

/-- `push` の 4 バイト（ASCII）。 -/
def PushEvent (event : Slice Std.U8) : Prop := event.val = PushBytes

/-- `workflow_dispatch` の 17 バイト（ASCII）。 -/
def WorkflowDispatchEvent (event : Slice Std.U8) : Prop := event.val = WorkflowDispatchBytes

/-- `should_run_ci_job`: `lean_only = true` のとき `Lean` 以外のジョブは必ずスキップされる。

Quint: `models/tooling/workflow_gate_veil.qnt` の `ciJobLeanOnlySkipsNonLean` -/
theorem ciJobLeanOnlySkipsNonLean
    (job : workflow.ci_check.ci_job.CiJob) (workflow_is_ci : Bool) (event : Slice Std.U8)
    (dispatch_filter : workflow.ci_check.dispatch_job_filter.DispatchJobFilter)
    (hne : job ≠ workflow.ci_check.ci_job.CiJob.Lean) :
    workflow.ci_check.decide.should_run_ci_job job workflow_is_ci event true dispatch_filter ⦃ b => b = false ⦄ := by
  unfold workflow.ci_check.decide.should_run_ci_job
  cases job
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]
  · exact absurd rfl hne
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]

/-- `should_run_ci_job`: `merge_group` イベントでは `QntMutants` ジョブは必ずスキップされる。

Quint: `models/tooling/workflow_gate_veil.qnt` の `ciJobMergeGroupSkipsQntMutants` -/
theorem ciJobMergeGroupSkipsQntMutants
    (workflow_is_ci : Bool) (event : Slice Std.U8) (lean_only : Bool)
    (dispatch_filter : workflow.ci_check.dispatch_job_filter.DispatchJobFilter)
    (hmg : MergeGroup event) :
    workflow.ci_check.decide.should_run_ci_job
      workflow.ci_check.ci_job.CiJob.QntMutants workflow_is_ci event lean_only dispatch_filter ⦃ b => b = false ⦄ := by
  unfold workflow.ci_check.decide.should_run_ci_job
  cases lean_only
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok]
    step as ⟨ s, hs ⟩
    step as ⟨ b, hb ⟩
    have hbt : b = true := hb.mpr (by rw [hmg, hs]; rfl)
    rw [hbt]
    simp only [↓reduceIte, WP.spec_ok]
  · simp only [↓reduceIte, bind_ok, Bool.false_eq_true, WP.spec_ok]

/-- `should_run_ci_job`: 他ワークフロー（`workflow_call`、`workflow_is_ci = false`）からは `dispatch_filter` に影響されず、`lean_only = false` かつ `QntMutants` 以外なら常に実行される。

Quint: `models/tooling/workflow_gate_veil.qnt` の `ciJobWorkflowCallUnaffectedByDispatchFilter` -/
theorem ciJobWorkflowCallUnaffectedByDispatchFilter
    (job : workflow.ci_check.ci_job.CiJob) (event : Slice Std.U8)
    (dispatch_filter : workflow.ci_check.dispatch_job_filter.DispatchJobFilter)
    (hne : job ≠ workflow.ci_check.ci_job.CiJob.QntMutants) :
    workflow.ci_check.decide.should_run_ci_job job false event false dispatch_filter ⦃ b => b = true ⦄ := by
  unfold workflow.ci_check.decide.should_run_ci_job
  cases job
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok, WP.spec_ok]
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok, WP.spec_ok]
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok, WP.spec_ok]
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok, WP.spec_ok]
  · simp only [Bool.false_eq_true, ↓reduceIte, bind_ok, WP.spec_ok]
  · exact absurd rfl hne

/-- `decide_syn_check_base`: `pull_request` では `pr_base` が有効なコミット名なら `ComparePullRequest`、空または全ゼロなら Fail Closed で `MissingBase` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckBasePullRequestRequiresCommit` -/
theorem synCheckBasePullRequestRequiresCommit
    (event pr_base merge_group_base push_before dispatch_base : Slice Std.U8)
    (hpr : PullRequestEvent event) :
    workflow.ci_check.decide.decide_syn_check_base event pr_base merge_group_base push_before dispatch_base ⦃ p =>
      (¬ MutateModel.EmptyOrZeros pr_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.ComparePullRequest) ∧
      (MutateModel.EmptyOrZeros pr_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.MissingBase) ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_base
  step as ⟨ s, hs ⟩
  step as ⟨ b, hb ⟩
  have hbt : b = true := hb.mpr (by rw [hpr, hs]; rfl)
  rw [hbt]
  simp only [↓reduceIte]
  step as ⟨ b1, hb1 ⟩
  cases hb1v : b1
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    exact ⟨fun hne => absurd (hb1.mp hb1v) hne, fun _ => trivial⟩
  · simp only [↓reduceIte, WP.spec_ok]
    exact ⟨fun _ => trivial, fun hz => absurd (hb1.mpr hz) (by rw [hb1v]; decide)⟩

/-- `decide_syn_check_base`: `merge_group` では `merge_group_base` が有効なコミット名なら `CompareMergeGroup`、空または全ゼロなら Fail Closed で `MissingBase` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckBaseMergeGroupRequiresCommit` -/
theorem synCheckBaseMergeGroupRequiresCommit
    (event pr_base merge_group_base push_before dispatch_base : Slice Std.U8)
    (hmg : MergeGroup event) :
    workflow.ci_check.decide.decide_syn_check_base event pr_base merge_group_base push_before dispatch_base ⦃ p =>
      (¬ MutateModel.EmptyOrZeros merge_group_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.CompareMergeGroup) ∧
      (MutateModel.EmptyOrZeros merge_group_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.MissingBase) ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_base
  step as ⟨ s, hs ⟩
  step as ⟨ b, hb ⟩
  have hbf : b = false := by
    cases h : b
    · rfl
    · exfalso
      have h1 : event.val = s.val := hb.mp h
      rw [hmg] at h1
      have h2 : MergeGroupBytes ≠ s.val := by rw [hs]; decide
      exact h2 h1
  rw [hbf]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s1, hs1 ⟩
  step as ⟨ b1, hb1 ⟩
  have hb1t : b1 = true := hb1.mpr (by rw [hmg, hs1]; rfl)
  rw [hb1t]
  simp only [↓reduceIte]
  step as ⟨ b2, hb2 ⟩
  cases hb2v : b2
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    exact ⟨fun hne => absurd (hb2.mp hb2v) hne, fun _ => trivial⟩
  · simp only [↓reduceIte, WP.spec_ok]
    exact ⟨fun _ => trivial, fun hz => absurd (hb2.mpr hz) (by rw [hb2v]; decide)⟩

/-- `decide_syn_check_base`: `push` では `push_before` が空または全ゼロなら正当なスキップ境界 `SkipBaseDiff`、有効なコミット名なら `ComparePushBefore` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckBasePushSkipsOnZeroBefore` -/
theorem synCheckBasePushSkipsOnZeroBefore
    (event pr_base merge_group_base push_before dispatch_base : Slice Std.U8)
    (hpush : PushEvent event) :
    workflow.ci_check.decide.decide_syn_check_base event pr_base merge_group_base push_before dispatch_base ⦃ p =>
      (¬ MutateModel.EmptyOrZeros push_before →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.ComparePushBefore) ∧
      (MutateModel.EmptyOrZeros push_before →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.SkipBaseDiff) ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_base
  step as ⟨ s, hs ⟩
  step as ⟨ b, hb ⟩
  have hbf : b = false := by
    cases h : b
    · rfl
    · exfalso
      have h1 : event.val = s.val := hb.mp h
      rw [hpush] at h1
      have h2 : PushBytes ≠ s.val := by rw [hs]; decide
      exact h2 h1
  rw [hbf]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s1, hs1 ⟩
  step as ⟨ b1, hb1 ⟩
  have hb1f : b1 = false := by
    cases h : b1
    · rfl
    · exfalso
      have h1 : event.val = s1.val := hb1.mp h
      rw [hpush] at h1
      have h2 : PushBytes ≠ s1.val := by rw [hs1]; decide
      exact h2 h1
  rw [hb1f]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s2, hs2 ⟩
  step as ⟨ b2, hb2 ⟩
  have hb2t : b2 = true := hb2.mpr (by rw [hpush, hs2]; rfl)
  rw [hb2t]
  simp only [↓reduceIte]
  step as ⟨ b3, hb3 ⟩
  cases hb3v : b3
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    exact ⟨fun hne => absurd (hb3.mp hb3v) hne, fun _ => trivial⟩
  · simp only [↓reduceIte, WP.spec_ok]
    exact ⟨fun _ => trivial, fun hz => absurd (hb3.mpr hz) (by rw [hb3v]; decide)⟩

/-- `decide_syn_check_base`: `workflow_dispatch` では `dispatch_base` が空または全ゼロなら `SkipBaseDiff`、有効なコミット名なら `CompareDispatchBase` を返す。

Quint: `models/tooling/workflow_ci.qnt` の `synCheckBaseDispatchSkipsOnEmpty` -/
theorem synCheckBaseDispatchSkipsOnEmpty
    (event pr_base merge_group_base push_before dispatch_base : Slice Std.U8)
    (hdisp : WorkflowDispatchEvent event) :
    workflow.ci_check.decide.decide_syn_check_base event pr_base merge_group_base push_before dispatch_base ⦃ p =>
      (¬ MutateModel.EmptyOrZeros dispatch_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.CompareDispatchBase) ∧
      (MutateModel.EmptyOrZeros dispatch_base →
        p = workflow.ci_check.syn_check_base_plan.SynCheckBasePlan.SkipBaseDiff) ⦄ := by
  unfold workflow.ci_check.decide.decide_syn_check_base
  step as ⟨ s, hs ⟩
  step as ⟨ b, hb ⟩
  have hbf : b = false := by
    cases h : b
    · rfl
    · exfalso
      have h1 : event.val = s.val := hb.mp h
      rw [hdisp] at h1
      have h2 : WorkflowDispatchBytes ≠ s.val := by rw [hs]; decide
      exact h2 h1
  rw [hbf]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s1, hs1 ⟩
  step as ⟨ b1, hb1 ⟩
  have hb1f : b1 = false := by
    cases h : b1
    · rfl
    · exfalso
      have h1 : event.val = s1.val := hb1.mp h
      rw [hdisp] at h1
      have h2 : WorkflowDispatchBytes ≠ s1.val := by rw [hs1]; decide
      exact h2 h1
  rw [hb1f]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s2, hs2 ⟩
  step as ⟨ b2, hb2 ⟩
  have hb2f : b2 = false := by
    cases h : b2
    · rfl
    · exfalso
      have h1 : event.val = s2.val := hb2.mp h
      rw [hdisp] at h1
      have h2 : WorkflowDispatchBytes ≠ s2.val := by rw [hs2]; decide
      exact h2 h1
  rw [hb2f]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s3, hs3 ⟩
  step as ⟨ b3, hb3 ⟩
  have hb3t : b3 = true := hb3.mpr (by rw [hdisp, hs3]; rfl)
  rw [hb3t]
  simp only [↓reduceIte]
  step as ⟨ b4, hb4 ⟩
  cases hb4v : b4
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    exact ⟨fun hne => absurd (hb4.mp hb4v) hne, fun _ => trivial⟩
  · simp only [↓reduceIte, WP.spec_ok]
    exact ⟨fun _ => trivial, fun hz => absurd (hb4.mpr hz) (by rw [hb4v]; decide)⟩

/-! ### CI で Veil 全状態検査（標本の定数と到達状態の範囲）を走らせるか -/

/-- `veil_changes::decide` はどの入力でも panic せず、求めるのはまだ観測していないものだけ。 -/
private theorem veil_decide_observe_spec (base : Slice Std.U8) (o : Observations) :
    workflow.veil_changes.decide.decide base o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold workflow.veil_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [NotObserved, *])

/-- 比べられる base が無い（空か `0` だけ、またはコミットでない）なら、追加の観測を求めずに終了し、Veil 全状態検査を走らせる。

Quint: `models/tooling/workflow_gate_veil.qnt` の `veilNoBaseRuns` -/
theorem veilNoBaseRuns (base : Slice Std.U8) (o : Observations)
    (h : MutateModel.EmptyOrZeros base ∨ o.base_is_commit = some false) :
    workflow.veil_changes.decide.decide base o ⦃ s => ∃ r, s = .Finish r ∧ Reason.runs r = ok true ⦄ := by
  unfold workflow.veil_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (
    rcases h with hzero | hnot
    · simp [Reason.runs, *]
    · cases c <;> simp [Reason.runs, *]
  )

/-- `pull_request` と `merge_group` 以外（`push`・`workflow_dispatch` 等）は `VeilBaseSource.None` を返し、base が空となるため Fail Closed で Veil 全状態検査を走らせる。

Quint: `models/tooling/workflow_gate_veil.qnt` の `veilOtherEventsRun` -/
theorem veilOtherEventsRun (event : Slice Std.U8)
    (hpr : ¬ PullRequestEvent event) (hmg : ¬ MergeGroup event) :
    workflow.veil_changes.base_source.VeilBaseSource.of event ⦃ src =>
      src = workflow.veil_changes.base_source.VeilBaseSource.None ⦄ := by
  unfold workflow.veil_changes.base_source.VeilBaseSource.of
  step as ⟨ s0, hs0 ⟩
  step as ⟨ b0, hb0 ⟩
  have hb0f : b0 = false := by
    cases h : b0
    · rfl
    · exfalso
      apply hpr
      unfold PullRequestEvent
      have h1 : event.val = s0.val := hb0.mp h
      rw [h1, hs0]
      rfl
  rw [hb0f]
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨ s1, hs1 ⟩
  step as ⟨ b1, hb1 ⟩
  have hb1f : b1 = false := by
    cases h : b1
    · rfl
    · exfalso
      apply hmg
      unfold MergeGroup
      have h1 : event.val = s1.val := hb1.mp h
      rw [h1, hs1]
      rfl
  rw [hb1f]
  simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]

/-- Veil 全状態検査を飛ばすのは、base が空でも `0` だけでもなく、コミットであることを観測し、関係するファイルが変わっていないことを観測したときだけ。

Quint: `models/tooling/workflow_gate_veil.qnt` の `veilSkipNeedsNoRelevantChange` -/
theorem veilSkipNeedsNoRelevantChange (base : Slice Std.U8) (o : Observations) :
    workflow.veil_changes.decide.decide base o ⦃ s => ∀ r, s = .Finish r → Reason.runs r = ok false →
      ¬ MutateModel.EmptyOrZeros base ∧ o.base_is_commit = some true ∧ o.relevant_change = some false ⦄ := by
  unfold workflow.veil_changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [Reason.runs, *])

/-- 比べられる base があり、Veil に関係するファイルが変わっていないと観測したら、飛ばす。判定が「いつも走らせる」に退化していない。

Quint: `models/tooling/workflow_gate_veil.qnt` の `veilUnchangedSkips` -/
theorem veilUnchangedSkips (base : Slice Std.U8) (o : Observations) (h : ¬ MutateModel.EmptyOrZeros base)
    (hc : o.base_is_commit = some true) (hr : o.relevant_change = some false) :
    workflow.veil_changes.decide.decide base o ⦃ s => s = .Finish .Unchanged ∧ Reason.runs .Unchanged = ok false ⦄ := by
  unfold workflow.veil_changes.decide.decide
  obtain ⟨c, r⟩ := o
  simp only at hc hr
  subst hc hr
  step as ⟨ b, hb ⟩
  cases b
  · exact absurd (hb.mp rfl) h
  · simp [Reason.runs]

@[step]
private theorem veil_relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    workflow.veil_changes.relevant.relevant path start «end» ⦃ _ => True ⦄ := by
  unfold workflow.veil_changes.relevant.relevant
  step*

private theorem veil_any_relevant_no_panic (changed : Slice Std.U8) :
    workflow.veil_changes.relevant.any_relevant changed ⦃ _ => True ⦄ := by
  unfold workflow.veil_changes.relevant.any_relevant workflow.veil_changes.relevant.any_relevant_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold workflow.veil_changes.relevant.any_relevant_loop.body
    step*
  · trivial

end fraktory_tool_decision.Workflow
