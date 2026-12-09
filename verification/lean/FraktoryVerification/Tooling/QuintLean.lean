import FraktoryVerification.Generated.FraktoryToolDecision
open Aeneas Aeneas.Std Result

/-!
Quint から Lean への翻訳判断（`fraktory_tool_decision::quint_lean`）の証明。

翻訳元の Quint モデルは `models/tooling/quint_lean.qnt` で、中核判定の定理名は
対応する不変条件の名前に合わせる。`sorry`・独自公理・`omega`・`simp_all` は一切使わず、
標準 3 公理のみで証明する。

| Quint の不変条件 | 定理 |
| --- | --- |
| `sharedActionRejected` | `sharedActionRejected` |
| `invariantOnlyMainBoolVal` | `invariantOnlyMainBoolVal` |
| `nondetAllowedOnlyInAction` | `nondetAllowedOnlyInAction` |
| `pureAndInitCannotReadState` | `pureAndInitCannotReadState` |
| `actionCallRequiresMatchingActionMode` | `actionCallRequiresMatchingActionMode` |
| `singletonTupleUnsupported` | `singletonTupleUnsupported` |
| `recordUniqueIffSingleMatch` | `recordUniqueIffSingleMatch` |
| `itfMissingRecorderNeverEmits` | `itfMissingRecorderNeverEmits` |
-/

namespace fraktory_tool_decision.QuintLean

open quint_lean.action_call_verdict
open quint_lean.itf_invariant_verdict
open quint_lean.let_binding_verdict
open quint_lean.mode_verdict
open quint_lean.opcode_category
open quint_lean.qualifier_kind
open quint_lean.record_match_verdict
open quint_lean.state_arg_verdict
open quint_lean.translation_mode
open quint_lean.tuple_support_verdict

/-! ### バイト列補助関数の仕様と無 panic 証明 -/

private theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

private theorem equal_loop_spec (left right : Slice Std.U8) (index : Std.Usize)
    (hlen : left.length = right.length) (h : index.val ≤ left.length)
    (hpre : left.val.take index.val = right.val.take index.val) :
    quint_lean.bytes.equal_loop left right index ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold quint_lean.bytes.equal_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => left.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ left.length ∧ left.val.take i.val = right.val.take i.val)
  · rintro i ⟨hi, hipre⟩
    unfold quint_lean.bytes.equal_loop.body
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
          rw [hi', take_succ_of_lt _ _ (by scalar_tac), take_succ_of_lt _ _ (by scalar_tac),
            hipre, ← hx, ← hy, hxy']
        refine ⟨by scalar_tac, hti, by scalar_tac⟩
    · rename_i hge
      have hil : i.val = left.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      have e := hipre
      rw [hil, List.take_of_length_le (le_of_eq rfl), hlen, List.take_of_length_le (le_of_eq rfl)] at e
      exact e
  · exact ⟨h, hpre⟩

/-- `quint_lean::bytes::equal` は panic せず、2 つのバイト列が等しいときだけ `true` を返す。 -/
@[step]
theorem equal_spec (left right : Slice Std.U8) :
    quint_lean.bytes.equal left right ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold quint_lean.bytes.equal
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

@[local step]
private theorem is_ascii_alphabetic_no_panic (b : Std.U8) :
    quint_lean.bytes.is_ascii_alphabetic b ⦃ _ => True ⦄ := by
  unfold quint_lean.bytes.is_ascii_alphabetic
  step*

@[local step]
private theorem is_ascii_alphanumeric_no_panic (b : Std.U8) :
    quint_lean.bytes.is_ascii_alphanumeric b ⦃ _ => True ⦄ := by
  unfold quint_lean.bytes.is_ascii_alphanumeric
  step*

/-! ### 判定結果ヘルパの仕様 -/

/-- `TranslationMode::is_action` は `Step` または `Init` のときだけ `true` を返す。 -/
@[step]
theorem translation_mode_is_action_spec (m : TranslationMode) :
    TranslationMode.is_action m ⦃ r => r = true ↔ (m = TranslationMode.Step ∨ m = TranslationMode.Init) ⦄ := by
  cases m <;> simp [TranslationMode.is_action]

/-- `ModeVerdict::is_accepted` は `Accepted _` のときだけ `true` を返す。 -/
@[step]
theorem mode_verdict_is_accepted_spec (v : ModeVerdict) :
    ModeVerdict.is_accepted v ⦃ r => r = true ↔ (∃ m, v = ModeVerdict.Accepted m) ⦄ := by
  cases v <;> simp [ModeVerdict.is_accepted]

/-- `LetBindingVerdict::is_supported` は `BindVal` または `BindNondet` のときだけ `true` を返す。 -/
@[step]
theorem let_binding_verdict_is_supported_spec (v : LetBindingVerdict) :
    LetBindingVerdict.is_supported v ⦃ r =>
      r = true ↔ (v = LetBindingVerdict.BindVal ∨ v = LetBindingVerdict.BindNondet) ⦄ := by
  cases v <;> simp [LetBindingVerdict.is_supported]

/-- `StateArgVerdict::is_allowed` は `NoState` または `PassCurrentState` のときだけ `true` を返す。 -/
@[step]
theorem state_arg_verdict_is_allowed_spec (v : StateArgVerdict) :
    StateArgVerdict.is_allowed v ⦃ r =>
      r = true ↔ (v = StateArgVerdict.NoState ∨ v = StateArgVerdict.PassCurrentState) ⦄ := by
  cases v <;> simp [StateArgVerdict.is_allowed]

/-- `ActionCallVerdict::is_allowed` は `PassCurrentAndNext` または `PassNextOnly` のときだけ `true` を返す。 -/
@[step]
theorem action_call_verdict_is_allowed_spec (v : ActionCallVerdict) :
    ActionCallVerdict.is_allowed v ⦃ r =>
      r = true ↔ (v = ActionCallVerdict.PassCurrentAndNext ∨ v = ActionCallVerdict.PassNextOnly) ⦄ := by
  cases v <;> simp [ActionCallVerdict.is_allowed]

/-- `TupleSupportVerdict::is_supported` は `Unit` または `Product` のときだけ `true` を返す。 -/
@[step]
theorem tuple_support_verdict_is_supported_spec (v : TupleSupportVerdict) :
    TupleSupportVerdict.is_supported v ⦃ r =>
      r = true ↔ (v = TupleSupportVerdict.Unit ∨ v = TupleSupportVerdict.Product) ⦄ := by
  cases v <;> simp [TupleSupportVerdict.is_supported]

/-- `RecordMatchVerdict::is_unique` は `Unique` のときだけ `true` を返す。 -/
@[step]
theorem record_match_verdict_is_unique_spec (v : RecordMatchVerdict) :
    RecordMatchVerdict.is_unique v ⦃ r => r = true ↔ v = RecordMatchVerdict.Unique ⦄ := by
  cases v <;> simp [RecordMatchVerdict.is_unique]

/-- `ItfInvariantVerdict::emits_check` は `ExpectTrue` または `ExpectFalse` のときだけ `true` を返す。 -/
@[step]
theorem itf_invariant_verdict_emits_check_spec (v : ItfInvariantVerdict) :
    ItfInvariantVerdict.emits_check v ⦃ r =>
      r = true ↔ (v = ItfInvariantVerdict.ExpectTrue ∨ v = ItfInvariantVerdict.ExpectFalse) ⦄ := by
  cases v <;> simp [ItfInvariantVerdict.emits_check]

/-- `OpcodeCategory::is_supported` は非対応 6 種以外のときだけ `true` を返す。 -/
@[step]
theorem opcode_category_is_supported_spec (c : OpcodeCategory) :
    OpcodeCategory.is_supported c ⦃ r =>
      r = true ↔
        (c ≠ OpcodeCategory.UnsupportedRecordOp ∧
         c ≠ OpcodeCategory.UnsupportedListOp ∧
         c ≠ OpcodeCategory.UnsupportedVariant ∧
         c ≠ OpcodeCategory.UnsupportedOneOf ∧
         c ≠ OpcodeCategory.UnsupportedSetFold ∧
         c ≠ OpcodeCategory.UnsupportedActionOp) ⦄ := by
  cases c <;> simp [OpcodeCategory.is_supported]

/-! ### Quint 不変条件に対応する中核判定の定理 -/

/-- `action` 定義が受理されるのは `in_init ≠ in_step` のときだけである。
    Quint: models/tooling/quint_lean.qnt :: sharedActionRejected -/
theorem sharedActionRejected (in_init in_step : Bool) :
    (do
      let v ← quint_lean.decide.decide_definition_mode QualifierKind.Action in_init in_step
      ModeVerdict.is_accepted v)
    ⦃ r => r = true ↔ in_init ≠ in_step ⦄ := by
  cases in_init <;> cases in_step <;>
    simp [quint_lean.decide.decide_definition_mode, ModeVerdict.is_accepted]

/-- 不変条件として選ばれるのは、主モジュールの `bool` 型 `val` 定義のときだけである。
    Quint: models/tooling/quint_lean.qnt :: invariantOnlyMainBoolVal -/
theorem invariantOnlyMainBoolVal (in_main : Bool) (q : QualifierKind) (is_bool : Bool) :
    quint_lean.decide.is_invariant_definition in_main q is_bool ⦃ r =>
      r = true ↔ (in_main = true ∧ q = QualifierKind.Val ∧ is_bool = true) ⦄ := by
  cases in_main <;> cases q <;> cases is_bool <;>
    simp [quint_lean.decide.is_invariant_definition]

/-- `let` 束縛の `nondet` が受理されるのは action の内側のときだけである。
    Quint: models/tooling/quint_lean.qnt :: nondetAllowedOnlyInAction -/
theorem nondetAllowedOnlyInAction (in_action : Bool) :
    (do
      let v ← quint_lean.decide.decide_let_binding QualifierKind.Nondet in_action
      LetBindingVerdict.is_supported v)
    ⦃ r => r = true ↔ in_action = true ⦄ := by
  cases in_action <;>
    simp [quint_lean.decide.decide_let_binding, LetBindingVerdict.is_supported]

/-- 状態変数読み出しは `Read` または `Step` のときだけ `PassCurrentState` を返し、`Pure`・`Init` では拒否される。 -/
@[step]
theorem decide_var_access_spec (caller : TranslationMode) :
    quint_lean.decide.decide_var_access caller ⦃ v =>
      v = StateArgVerdict.PassCurrentState ↔
        (caller = TranslationMode.Read ∨ caller = TranslationMode.Step) ⦄ := by
  cases caller <;> simp [quint_lean.decide.decide_var_access]

/-- 状態引数の受け渡しが許されるのは、呼び出し先が `Pure` か、`Read` を `Read`/`Step` から呼ぶときだけである。
    Quint: models/tooling/quint_lean.qnt :: pureAndInitCannotReadState -/
theorem pureAndInitCannotReadState (callee caller : TranslationMode) :
    (do
      let v ← quint_lean.decide.decide_state_arg callee caller
      StateArgVerdict.is_allowed v)
    ⦃ r =>
      r = true ↔
        (callee = TranslationMode.Pure ∨
         (callee = TranslationMode.Read ∧ (caller = TranslationMode.Read ∨ caller = TranslationMode.Step))) ⦄ := by
  cases callee <;> cases caller <;>
    simp [quint_lean.decide.decide_state_arg, quint_lean.decide.decide_var_access, StateArgVerdict.is_allowed]

/-- action 同士の呼び出しが許されるのは `(Step, Step)` または `(Init, Init)` のときだけである。
    Quint: models/tooling/quint_lean.qnt :: actionCallRequiresMatchingActionMode -/
theorem actionCallRequiresMatchingActionMode (callee caller : TranslationMode) :
    (do
      let v ← quint_lean.decide.decide_action_call callee caller
      ActionCallVerdict.is_allowed v)
    ⦃ r =>
      r = true ↔
        ((callee = TranslationMode.Step ∧ caller = TranslationMode.Step) ∨
         (callee = TranslationMode.Init ∧ caller = TranslationMode.Init)) ⦄ := by
  cases callee <;> cases caller <;>
    simp [quint_lean.decide.decide_action_call, ActionCallVerdict.is_allowed]

/-- タプル要素数が変換対応しているのは、要素数が `1` でないときだけである。
    Quint: models/tooling/quint_lean.qnt :: singletonTupleUnsupported -/
theorem singletonTupleUnsupported (len : Std.Usize) :
    (do
      let v ← quint_lean.decide.decide_tuple_arity len
      TupleSupportVerdict.is_supported v)
    ⦃ r => r = true ↔ len ≠ 1#usize ⦄ := by
  unfold quint_lean.decide.decide_tuple_arity
  split
  · step*
  · split <;> step*

/-- `is_valid_tuple_item_index` は 1 始まりの範囲 `1 ≤ index ∧ index ≤ member_count` のときだけ `true` を返す。 -/
theorem is_valid_tuple_item_index_spec (index member_count : Std.Usize) :
    quint_lean.decide.is_valid_tuple_item_index index member_count ⦃ r =>
      r = true ↔ (1 ≤ index.val ∧ index.val ≤ member_count.val) ⦄ := by
  unfold quint_lean.decide.is_valid_tuple_item_index
  split
  · rename_i h1
    simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro h2
      exact ⟨by scalar_tac, by scalar_tac⟩
    · rintro ⟨_, h2⟩
      scalar_tac
  · rename_i h1
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    rintro ⟨hge, _⟩
    scalar_tac

/-- 構造的レコード型が一意に解決されるのは一致件数がちょうど `1` のときだけである。
    Quint: models/tooling/quint_lean.qnt :: recordUniqueIffSingleMatch -/
theorem recordUniqueIffSingleMatch (count : Std.Usize) :
    (do
      let v ← quint_lean.decide.decide_record_match count
      RecordMatchVerdict.is_unique v)
    ⦃ r => r = true ↔ count = 1#usize ⦄ := by
  unfold quint_lean.decide.decide_record_match
  split
  · step*
  · split <;> step*

/-- ITF 実行記録で不変条件検査の定理を出力するのは、次状態があり記録が存在するとき、または最終状態で全不変条件保持が確認済みのときだけである。
    Quint: models/tooling/quint_lean.qnt :: itfMissingRecorderNeverEmits -/
theorem itfMissingRecorderNeverEmits (has_next rec_present rec_val hold_at_end : Bool) :
    (do
      let v ← quint_lean.decide.decide_itf_invariant has_next rec_present rec_val hold_at_end
      ItfInvariantVerdict.emits_check v)
    ⦃ r =>
      r = true ↔
        ((has_next = true ∧ rec_present = true) ∨ (has_next = false ∧ hold_at_end = true)) ⦄ := by
  cases has_next <;> cases rec_present <;> cases rec_val <;> cases hold_at_end <;>
    simp [quint_lean.decide.decide_itf_invariant, ItfInvariantVerdict.emits_check]

/-! ### バイト列分類・識別子・予約語・原子項判定の無 panic 証明 -/

/-- `QualifierKind::parse_bytes` はどのバイト列でも panic しない。 -/
@[step]
theorem qualifier_kind_parse_bytes_no_panic (bytes : Slice Std.U8) :
    QualifierKind.parse_bytes bytes ⦃ _ => True ⦄ := by
  unfold QualifierKind.parse_bytes
  step*

@[local step]
private theorem is_arithmetic_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_arithmetic_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_arithmetic_opcode
  step*

@[local step]
private theorem is_comparison_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_comparison_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_comparison_opcode
  step*

@[local step]
private theorem is_logic_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_logic_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_logic_opcode
  step*

@[local step]
private theorem is_set_or_tuple_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_set_or_tuple_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_set_or_tuple_opcode
  step*

@[local step]
private theorem is_map_list_record_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_map_list_record_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_map_list_record_opcode
  step*

@[local step]
private theorem is_collection_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_collection_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_collection_opcode
  step*

@[local step]
private theorem is_unsupported_list_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_unsupported_list_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_unsupported_list_opcode
  step*

@[local step]
private theorem is_unsupported_action_opcode_no_panic (bytes : Slice Std.U8) :
    quint_lean.opcode_category.is_unsupported_action_opcode bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.opcode_category.is_unsupported_action_opcode
  step*

/-- `OpcodeCategory::classify_bytes` はどのバイト列でも panic しない。 -/
@[step]
theorem opcode_category_classify_bytes_no_panic (bytes : Slice Std.U8) :
    OpcodeCategory.classify_bytes bytes ⦃ _ => True ⦄ := by
  unfold OpcodeCategory.classify_bytes
  step*

private theorem is_plain_ascii_ident_loop0_no_panic (bytes : Slice Std.U8) (i : Std.Usize)
    (hi : i.val ≤ bytes.length) :
    quint_lean.decide.is_plain_ascii_ident_loop0 bytes i ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_plain_ascii_ident_loop0
  apply loop.spec_decr_nat (fun (k : Std.Usize) => bytes.length - k.val)
    (fun (k : Std.Usize) => k.val ≤ bytes.length)
  · intro k hk
    unfold quint_lean.decide.is_plain_ascii_ident_loop0.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ b, _ ⟩
      step as ⟨ b1 ⟩
      split
      · step as ⟨ k', hk' ⟩
        exact ⟨by scalar_tac, by scalar_tac⟩
      · split
        · step as ⟨ k', hk' ⟩
          exact ⟨by scalar_tac, by scalar_tac⟩
        · simp
    · simp
  · exact hi

private theorem is_plain_ascii_ident_loop1_no_panic (bytes : Slice Std.U8) (i : Std.Usize)
    (hi : i.val ≤ bytes.length) :
    quint_lean.decide.is_plain_ascii_ident_loop1 bytes i ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_plain_ascii_ident_loop1
  apply loop.spec_decr_nat (fun (k : Std.Usize) => bytes.length - k.val)
    (fun (k : Std.Usize) => k.val ≤ bytes.length)
  · intro k hk
    unfold quint_lean.decide.is_plain_ascii_ident_loop1.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ b, _ ⟩
      step as ⟨ b1 ⟩
      split
      · step as ⟨ k', hk' ⟩
        exact ⟨by scalar_tac, by scalar_tac⟩
      · split
        · step as ⟨ k', hk' ⟩
          exact ⟨by scalar_tac, by scalar_tac⟩
        · simp
    · simp
  · exact hi

/-- `is_plain_ascii_ident` はどのバイト列でも panic しない。 -/
@[step]
theorem is_plain_ascii_ident_no_panic (bytes : Slice Std.U8) :
    quint_lean.decide.is_plain_ascii_ident bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_plain_ascii_ident
  step as ⟨ emp, hemp ⟩
  split
  · simp
  · have hpos : 0 < bytes.length := by scalar_tac
    step as ⟨ first, _ ⟩
    step as ⟨ b1 ⟩
    split
    · exact is_plain_ascii_ident_loop0_no_panic bytes 1#usize (by scalar_tac)
    · split
      · exact is_plain_ascii_ident_loop1_no_panic bytes 1#usize (by scalar_tac)
      · simp

@[local step]
private theorem is_lean_keyword_a_to_f_no_panic (bytes : Slice Std.U8) (hpos : 0 < bytes.length) :
    quint_lean.decide.is_lean_keyword_a_to_f bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_lean_keyword_a_to_f
  step as ⟨ c, _ ⟩
  split <;> step*

@[local step]
private theorem is_lean_keyword_h_to_o_no_panic (bytes : Slice Std.U8) (hpos : 0 < bytes.length) :
    quint_lean.decide.is_lean_keyword_h_to_o bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_lean_keyword_h_to_o
  step as ⟨ c, _ ⟩
  split <;> step*

@[local step]
private theorem is_lean_keyword_p_to_w_no_panic (bytes : Slice Std.U8) (hpos : 0 < bytes.length) :
    quint_lean.decide.is_lean_keyword_p_to_w bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_lean_keyword_p_to_w
  step as ⟨ c, _ ⟩
  split <;> step*

/-- `is_lean_keyword` はどのバイト列でも panic しない。 -/
@[step]
theorem is_lean_keyword_no_panic (bytes : Slice Std.U8) :
    quint_lean.decide.is_lean_keyword bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_lean_keyword
  step as ⟨ emp, hemp ⟩
  split
  · simp
  · have hpos : 0 < bytes.length := by scalar_tac
    step as ⟨ c, _ ⟩
    split
    · step*
    · step*
    · step*
    · step*
    · repeat
        first
        | split
        | exact is_lean_keyword_a_to_f_no_panic bytes hpos
        | exact is_lean_keyword_h_to_o_no_panic bytes hpos
        | exact is_lean_keyword_p_to_w_no_panic bytes hpos
        | simp

/-- `needs_lean_quoting` はどのバイト列でも panic しない。 -/
@[step]
theorem needs_lean_quoting_no_panic (bytes : Slice Std.U8) :
    quint_lean.decide.needs_lean_quoting bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.needs_lean_quoting
  step*

/-- `is_generated_name` はどのバイト列でも panic しない。 -/
@[step]
theorem is_generated_name_no_panic (bytes : Slice Std.U8) :
    quint_lean.decide.is_generated_name bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_generated_name
  step*

@[local step]
private theorem is_left_angle_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    quint_lean.decide.is_left_angle bytes i ⦃ r => r = true → i.val + 3 ≤ bytes.length ⦄ := by
  unfold quint_lean.decide.is_left_angle
  step*

@[local step]
private theorem is_right_angle_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    quint_lean.decide.is_right_angle bytes i ⦃ r => r = true → i.val + 3 ≤ bytes.length ⦄ := by
  unfold quint_lean.decide.is_right_angle
  step*

@[local step]
private theorem step_atomic_spec (bytes : Slice Std.U8) (i depth : Std.Usize) (mode : Std.U8)
    (hi : i.val < bytes.length) (hdepth : depth.val ≤ i.val) :
    quint_lean.decide.step_atomic bytes i depth mode ⦃ res =>
      i.val < res.1.val ∧ res.1.val ≤ bytes.length ∧ res.2.1.val ≤ res.1.val ⦄ := by
  unfold quint_lean.decide.step_atomic
  step*
  all_goals (split <;> step*)

private theorem is_atomic_term_loop0_no_panic (bytes : Slice Std.U8) (i depth : Std.Usize) (mode : Std.U8)
    (hi : i.val ≤ bytes.length) (hdepth : depth.val ≤ i.val) :
    quint_lean.decide.is_atomic_term_loop0 bytes i depth mode ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_atomic_term_loop0
  apply loop.spec_decr_nat (fun (s : Std.Usize × Std.Usize × Std.U8) => bytes.length - s.1.val)
    (fun (s : Std.Usize × Std.Usize × Std.U8) => s.1.val ≤ bytes.length ∧ s.2.1.val ≤ s.1.val)
  · rintro ⟨k, d, m⟩ ⟨hk, hd⟩
    unfold quint_lean.decide.is_atomic_term_loop0.body
    dsimp only
    split
    · rename_i hlt
      have hk_lt : k.val < bytes.length := by scalar_tac
      step as ⟨ next_i, next_depth, next_mode, ok1, hinc, hle, hd' ⟩
      split
      · simp only [WP.spec_ok]
        exact ⟨hle, hd', by scalar_tac⟩
      · simp
    · simp
  · exact ⟨hi, hdepth⟩

private theorem is_atomic_term_loop1_no_panic (bytes : Slice Std.U8) (i depth : Std.Usize) (mode : Std.U8)
    (hi : i.val ≤ bytes.length) (hdepth : depth.val ≤ i.val) :
    quint_lean.decide.is_atomic_term_loop1 bytes i depth mode ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_atomic_term_loop1
  apply loop.spec_decr_nat (fun (s : Std.Usize × Std.Usize × Std.U8) => bytes.length - s.1.val)
    (fun (s : Std.Usize × Std.Usize × Std.U8) => s.1.val ≤ bytes.length ∧ s.2.1.val ≤ s.1.val)
  · rintro ⟨k, d, m⟩ ⟨hk, hd⟩
    unfold quint_lean.decide.is_atomic_term_loop1.body
    dsimp only
    split
    · rename_i hlt
      have hk_lt : k.val < bytes.length := by scalar_tac
      step as ⟨ next_i, next_depth, next_mode, ok1, hinc, hle, hd' ⟩
      split
      · simp only [WP.spec_ok]
        exact ⟨hle, hd', by scalar_tac⟩
      · simp
    · simp
  · exact ⟨hi, hdepth⟩

private theorem is_atomic_term_loop2_no_panic (bytes : Slice Std.U8) (i depth : Std.Usize) (mode : Std.U8)
    (hi : i.val ≤ bytes.length) (hdepth : depth.val ≤ i.val) :
    quint_lean.decide.is_atomic_term_loop2 bytes i depth mode ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_atomic_term_loop2
  apply loop.spec_decr_nat (fun (s : Std.Usize × Std.Usize × Std.U8) => bytes.length - s.1.val)
    (fun (s : Std.Usize × Std.Usize × Std.U8) => s.1.val ≤ bytes.length ∧ s.2.1.val ≤ s.1.val)
  · rintro ⟨k, d, m⟩ ⟨hk, hd⟩
    unfold quint_lean.decide.is_atomic_term_loop2.body
    dsimp only
    split
    · rename_i hlt
      have hk_lt : k.val < bytes.length := by scalar_tac
      step as ⟨ next_i, next_depth, next_mode, ok1, hinc, hle, hd' ⟩
      split
      · simp only [WP.spec_ok]
        exact ⟨hle, hd', by scalar_tac⟩
      · simp
    · simp
  · exact ⟨hi, hdepth⟩

/-- `is_atomic_term` はどのバイト列でも panic しない。 -/
@[step]
theorem is_atomic_term_no_panic (bytes : Slice Std.U8) :
    quint_lean.decide.is_atomic_term bytes ⦃ _ => True ⦄ := by
  unfold quint_lean.decide.is_atomic_term
  step as ⟨ emp, hemp ⟩
  split
  · simp
  · have hpos : 0 < bytes.length := by scalar_tac
    step as ⟨ b0, _ ⟩
    split
    · simp
    · split
      · split
        · step as ⟨ b1, _ ⟩
          split
          · simp
          · exact is_atomic_term_loop0_no_panic bytes 0#usize 0#usize 0#u8 (by simp) (by simp)
        · exact is_atomic_term_loop1_no_panic bytes 0#usize 0#usize 0#u8 (by simp) (by simp)
      · exact is_atomic_term_loop2_no_panic bytes 0#usize 0#usize 0#u8 (by simp) (by simp)

end fraktory_tool_decision.QuintLean
