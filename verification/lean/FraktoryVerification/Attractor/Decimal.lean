import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
`attractor::decimal`（`EdgeWeight`・`MaxRetries`・`Timeout` が共有する 10 進数読み取り補助）の
`is_ascii_digit`・`leading_digit_count`・`decimal_value` が、どのバイト列でも panic せず、
ASCII 10 進数字の判定・先頭数字長・`u64` 範囲内の 10 進整数変換と桁あふれ／非数字拒否・
先頭ゼロ正規化をすべて満たすことを標準 3 公理のみで示す。
-/

namespace fraktory_domain.attractor.decimal

/-- バイトが ASCII 10 進数字（`'0'`〜`'9'`、48〜57）である。Rust の関数を参照せず仕様として直接書く。 -/
def IsAsciiDigit (b : Std.U8) : Prop :=
  48 ≤ b.val ∧ b.val ≤ 57

/-- バイト列のすべての要素が ASCII 10 進数字である。 -/
def AllAsciiDigits (l : List Std.U8) : Prop :=
  ∀ (i : Nat) (hi : i < l.length), IsAsciiDigit l[i]

/-- バイト列を先頭から 10 進整数（自然数）として読んだ値（蓄積値 `acc` から開始）。 -/
def evalDigitsFrom (acc : Nat) : List Std.U8 → Nat
  | [] => acc
  | b :: rest => evalDigitsFrom (acc * 10 + (b.val - 48)) rest

/-- バイト列を 10 進整数（自然数）として読んだ値。 -/
def evalDigits (l : List Std.U8) : Nat :=
  evalDigitsFrom 0 l

private theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

private theorem evalDigitsFrom_append (acc : Nat) (l₁ l₂ : List Std.U8) :
    evalDigitsFrom acc (l₁ ++ l₂) = evalDigitsFrom (evalDigitsFrom acc l₁) l₂ := by
  induction l₁ generalizing acc with
  | nil => rfl
  | cons b rest ih =>
    change evalDigitsFrom (acc * 10 + (b.val - 48)) (rest ++ l₂) =
      evalDigitsFrom (evalDigitsFrom (acc * 10 + (b.val - 48)) rest) l₂
    exact ih (acc * 10 + (b.val - 48))

private theorem evalDigits_take_succ (l : List Std.U8) (n : Nat) (h : n < l.length) :
    evalDigits (l.take (n + 1)) = evalDigits (l.take n) * 10 + (l[n].val - 48) := by
  unfold evalDigits
  rw [take_succ_of_lt l n h, evalDigitsFrom_append]
  rfl

private theorem evalDigitsFrom_le (acc : Nat) (l : List Std.U8) :
    acc ≤ evalDigitsFrom acc l := by
  induction l generalizing acc with
  | nil => exact Nat.le_refl acc
  | cons b rest ih =>
    unfold evalDigitsFrom
    have h1 : acc ≤ acc * 10 := Nat.le_mul_of_pos_right acc (by decide)
    have h2 : acc ≤ acc * 10 + (b.val - 48) := Nat.le_trans h1 (Nat.le_add_right _ _)
    exact Nat.le_trans h2 (ih _)

private theorem evalDigits_take_le (l : List Std.U8) (n : Nat) :
    evalDigits (l.take n) ≤ evalDigits l := by
  have hsplit : l = l.take n ++ l.drop n := (List.take_append_drop n l).symm
  conv_rhs => rw [hsplit]
  unfold evalDigits
  rw [evalDigitsFrom_append]
  exact evalDigitsFrom_le _ _

private theorem zero_byte_val : (48#u8).val = 48 := by
  scalar_tac

private theorem evalDigits_cons_zero (l : List Std.U8) :
    evalDigits (48#u8 :: l) = evalDigits l := by
  change evalDigitsFrom (0 * 10 + ((48#u8).val - 48)) l = evalDigitsFrom 0 l
  rw [zero_byte_val]

private theorem allAsciiDigits_cons_zero_iff (l : List Std.U8) :
    AllAsciiDigits (48#u8 :: l) ↔ AllAsciiDigits l := by
  constructor
  · intro hall i hi
    have h := hall (i + 1) (Nat.succ_lt_succ hi)
    simpa using h
  · intro hall i hi
    cases i with
    | zero =>
      simp only [List.getElem_cons_zero, IsAsciiDigit]
      rw [zero_byte_val]
      decide
    | succ k =>
      have hk : k < l.length := Nat.lt_of_succ_lt_succ hi
      simpa using hall k hk

/-! 非形式の筋: `is_ascii_digit` は `48 ≤ byte` と `byte ≤ 57` の 2 段分岐であり、
両条件を満たすときだけ `true` を返す。 -/
/-- `is_ascii_digit` は panic せず、バイトが `'0'`〜`'9'`（48〜57）のときだけ `true` を返す。 -/
@[step]
theorem is_ascii_digit_spec (b : Std.U8) :
    is_ascii_digit b ⦃ r => r = true ↔ IsAsciiDigit b ⦄ := by
  unfold is_ascii_digit IsAsciiDigit
  split_ifs <;>
    simp only [WP.spec_ok, false_iff, Bool.false_eq_true] <;>
    scalar_tac

/-! 非形式の筋: `leading_digit_count_loop` は `count` から始めて ASCII 数字である限り 1 ずつ進める。
ループ不変条件は「`count ≤ bytes.length` かつ `count` より前がすべて ASCII 数字」。
終了時は末尾に達しているか、`count` 位置のバイトが非数字である。 -/
/-- `leading_digit_count_loop` は panic せず、先頭からの連続 ASCII 数字長を返す。 -/
theorem leading_digit_count_loop_spec (bytes : Slice Std.U8) (count : Std.Usize)
    (hle : count.val ≤ bytes.length)
    (hpre : ∀ (j : Nat) (hj : j < bytes.length), j < count.val → IsAsciiDigit bytes.val[j]) :
    leading_digit_count_loop bytes count ⦃ r =>
      r.val ≤ bytes.length ∧
      (∀ (j : Nat) (hj : j < bytes.length), j < r.val → IsAsciiDigit bytes.val[j]) ∧
      (∀ (hlt : r.val < bytes.length), ¬ IsAsciiDigit bytes.val[r.val]) ⦄ := by
  unfold leading_digit_count_loop
  apply loop.spec_decr_nat (fun (c : Std.Usize) => bytes.length - c.val)
    (fun (c : Std.Usize) =>
      c.val ≤ bytes.length ∧
      ∀ (j : Nat) (hj : j < bytes.length), j < c.val → IsAsciiDigit bytes.val[j])
  · rintro c ⟨hc, hcpre⟩
    unfold leading_digit_count_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ b, hb ⟩
      step as ⟨ d, hd ⟩
      split
      · rename_i hdt
        step as ⟨ c', hc' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hjlt'
        by_cases hjlt : j < c.val
        · exact hcpre j hj hjlt
        · have hjeq : j = c.val := by scalar_tac
          subst hjeq
          rw [← hb]
          exact hd.mp hdt
      · rename_i hdf
        simp only [WP.spec_ok]
        refine ⟨hc, hcpre, ?_⟩
        intro _ hdig
        rw [← hb] at hdig
        exact hdf (hd.mpr hdig)
    · rename_i hge
      simp only [WP.spec_ok]
      refine ⟨hc, hcpre, ?_⟩
      intro hlt
      exact False.elim (by scalar_tac)
  · exact ⟨hle, hpre⟩

/-! 非形式の筋: `leading_digit_count` は `leading_digit_count_loop` を `0` から開始する。 -/
/-- `leading_digit_count` は panic せず、先頭からの連続 ASCII 数字長（長さ以下、範囲内はすべて数字、
直後があれば非数字）を返す。 -/
@[step]
theorem leading_digit_count_spec (bytes : Slice Std.U8) :
    leading_digit_count bytes ⦃ r =>
      r.val ≤ bytes.length ∧
      (∀ (j : Nat) (hj : j < bytes.length), j < r.val → IsAsciiDigit bytes.val[j]) ∧
      (∀ (hlt : r.val < bytes.length), ¬ IsAsciiDigit bytes.val[r.val]) ⦄ := by
  unfold leading_digit_count
  exact leading_digit_count_loop_spec bytes 0#usize (Nat.zero_le _)
    (fun j _ hj => False.elim (Nat.not_lt_zero j hj))

/-! 非形式の筋: `leading_digit_count_spec` から、`r.val = bytes.length` なら全要素が数字、
逆に全要素が数字なら `r.val < bytes.length` が矛盾し `r.val = bytes.length` となる。 -/
/-- `leading_digit_count` がバイト列の長さと一致することと、すべてのバイトが ASCII 数字であることは同値。 -/
theorem leading_digit_count_eq_len_iff (bytes : Slice Std.U8) :
    leading_digit_count bytes ⦃ r => r.val = bytes.length ↔ AllAsciiDigits bytes.val ⦄ := by
  apply WP.spec_mono (leading_digit_count_spec bytes)
  rintro r ⟨hr, hpre, hstop⟩
  constructor
  · intro heq i hi
    have hi' : i < r.val := by rw [heq]; exact hi
    exact hpre i hi hi'
  · intro hall
    by_cases hlt : r.val < bytes.length
    · exact False.elim (hstop hlt (hall r.val hlt))
    · exact Nat.le_antisymm hr (Nat.le_of_not_lt hlt)

/-! 非形式の筋: `leading_digit_count_spec` から、`r.val = 0` のときは空列または先頭が非数字であり、
逆も成り立つ。 -/
/-- `leading_digit_count` が 0 であることと、空列または先頭バイトが非数字であることは同値。 -/
theorem leading_digit_count_zero_iff (bytes : Slice Std.U8) :
    leading_digit_count bytes ⦃ r =>
      r.val = 0 ↔ bytes.val = [] ∨ ∃ h : 0 < bytes.length, ¬ IsAsciiDigit bytes.val[0] ⦄ := by
  apply WP.spec_mono (leading_digit_count_spec bytes)
  rintro r ⟨hr, hpre, hstop⟩
  constructor
  · intro hzero
    by_cases hempty : bytes.length = 0
    · left
      exact List.eq_nil_of_length_eq_zero hempty
    · right
      have hpos : 0 < bytes.length := Nat.pos_of_ne_zero hempty
      refine ⟨hpos, ?_⟩
      have hlt : r.val < bytes.length := by rw [hzero]; exact hpos
      have hnd := hstop hlt
      simpa [hzero] using hnd
  · rintro (hnil | ⟨hpos, hnd⟩)
    · have hlen : bytes.length = 0 := by simp [Slice.length, hnil]
      exact Nat.eq_zero_of_le_zero (by rw [← hlen]; exact hr)
    · by_cases hzero : r.val = 0
      · exact hzero
      · have hrpos : 0 < r.val := Nat.pos_of_ne_zero hzero
        exact False.elim (hnd (hpre 0 hpos hrpos))

/-! 非形式の筋: 空スライスでは `leading_digit_count_spec` の `r.val ≤ 0` から `r.val = 0` が従う。 -/
/-- 空バイト列に対する `leading_digit_count` は必ず `0` を返す。 -/
theorem leading_digit_count_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    leading_digit_count bytes ⦃ r => r.val = 0 ⦄ := by
  apply WP.spec_mono (leading_digit_count_zero_iff bytes)
  intro r hr
  exact hr.mpr (Or.inl h)

/-! 非形式の筋: `decimal_value_loop` は各桁で ASCII 数字を確かめ、`value * 10 + (byte - 48)` を
`checked_mul` と `checked_add` で更新する。不変条件は「`index ≤ digits.length`、
`index` より前がすべて数字、`value.val = evalDigits (digits.val.take index.val)`」。
途中で非数字に出会えば `¬ AllAsciiDigits`、桁あふれすれば `evalDigits` の単調性より
`U64.max < evalDigits digits.val` が従い、末尾まで到達すれば `AllAsciiDigits` と値の一致が従う。 -/
/-- `decimal_value_loop` は panic せず、全桁が数字かつ `u64` 範囲内なら `some` でその 10 進値を、
非数字または桁あふれなら `none` を返す。 -/
theorem decimal_value_loop_spec (digits : Slice Std.U8) (value : Std.U64) (index : Std.Usize)
    (hle : index.val ≤ digits.length)
    (hpre : ∀ (j : Nat) (hj : j < digits.length), j < index.val → IsAsciiDigit digits.val[j])
    (hval : value.val = evalDigits (digits.val.take index.val)) :
    decimal_value_loop digits value index ⦃ r =>
      match r with
      | some v => AllAsciiDigits digits.val ∧ v.val = evalDigits digits.val
      | none => ¬ AllAsciiDigits digits.val ∨ U64.max < evalDigits digits.val ⦄ := by
  unfold decimal_value_loop
  apply loop.spec_decr_nat (fun (st : Std.U64 × Std.Usize) => digits.length - st.2.val)
    (fun (st : Std.U64 × Std.Usize) =>
      st.2.val ≤ digits.length ∧
      (∀ (j : Nat) (hj : j < digits.length), j < st.2.val → IsAsciiDigit digits.val[j]) ∧
      st.1.val = evalDigits (digits.val.take st.2.val))
  · rintro ⟨v, i⟩ ⟨hi, hipre, hival⟩
    unfold decimal_value_loop.body
    dsimp only
    split
    · rename_i hlt
      have hilt : i.val < digits.length := by scalar_tac
      step as ⟨ byte, hbyte ⟩
      step as ⟨ d, hd ⟩
      split
      · rename_i hdt
        have hdig : IsAsciiDigit byte := hd.mp hdt
        have hge48 : 48 ≤ byte.val := hdig.1
        step as ⟨ i1, hi1 ⟩
        simp only [lift]
        have hfrom : (core.convert.num.FromU64U8.from i1).val = byte.val - 48 := by
          rw [core.convert.num.FromU64U8.from_val_eq]
          scalar_tac
        have hmul_spec := U64.checked_mul_bv_spec v 10#u64
        cases hmul : v.checked_mul 10#u64 with
        | none =>
          rw [hmul] at hmul_spec
          simp only [bind_ok, WP.spec_ok]
          right
          have hstep : evalDigits (digits.val.take (i.val + 1)) = v.val * 10 + (byte.val - 48) := by
            rw [evalDigits_take_succ digits.val i.val hilt, ← hival, hbyte]
          have h1 : v.val * 10 ≤ evalDigits (digits.val.take (i.val + 1)) := by
            rw [hstep]
            exact Nat.le_add_right _ _
          have h2 : evalDigits (digits.val.take (i.val + 1)) ≤ evalDigits digits.val :=
            evalDigits_take_le digits.val (i.val + 1)
          have hgt : U64.max < v.val * 10 := by simpa using hmul_spec
          exact Nat.lt_of_lt_of_le hgt (Nat.le_trans h1 h2)
        | some shifted =>
          rw [hmul] at hmul_spec
          simp only [bind_ok]
          have hshifted : shifted.val = v.val * 10 := by simpa using hmul_spec.2.1
          have hadd_spec := U64.checked_add_bv_spec shifted (core.convert.num.FromU64U8.from i1)
          cases hadd : shifted.checked_add (core.convert.num.FromU64U8.from i1) with
          | none =>
            rw [hadd] at hadd_spec
            simp only [WP.spec_ok]
            right
            have hstep : evalDigits (digits.val.take (i.val + 1)) = v.val * 10 + (byte.val - 48) := by
              rw [evalDigits_take_succ digits.val i.val hilt, ← hival, hbyte]
            have hgt : U64.max < evalDigits (digits.val.take (i.val + 1)) := by
              rw [hstep, ← hshifted, ← hfrom]
              exact hadd_spec
            exact Nat.lt_of_lt_of_le hgt (evalDigits_take_le digits.val (i.val + 1))
          | some next =>
            rw [hadd] at hadd_spec
            dsimp only
            step as ⟨ i', hi' ⟩
            refine ⟨by scalar_tac, ?_, ?_, by scalar_tac⟩
            · intro j hj hjlt'
              by_cases hjlt : j < i.val
              · exact hipre j hj hjlt
              · have hjeq : j = i.val := by scalar_tac
                subst hjeq
                rw [← hbyte]
                exact hdig
            · rw [hi', evalDigits_take_succ digits.val i.val hilt, ← hival, ← hbyte]
              have hnext : next.val = shifted.val + (core.convert.num.FromU64U8.from i1).val := hadd_spec.2.1
              rw [hnext, hshifted, hfrom]
      · rename_i hdf
        simp only [WP.spec_ok]
        left
        intro hall
        have hdig : IsAsciiDigit byte := by
          rw [hbyte]
          exact hall i.val hilt
        exact hdf (hd.mpr hdig)
    · rename_i hge
      have hieq : i.val = digits.length := by scalar_tac
      simp only [WP.spec_ok]
      constructor
      · intro j hj
        have hj' : j < i.val := by rw [hieq]; exact hj
        exact hipre j hj hj'
      · rw [hival, hieq, List.take_of_length_le (Nat.le_refl _)]
  · exact ⟨hle, hpre, hval⟩

/-! 非形式の筋: `decimal_value` は `decimal_value_loop` を `(0, 0)` から開始する。 -/
/-- `decimal_value` は panic せず、全バイトが ASCII 数字かつ 10 進値が `u64::MAX` 以下なら
`some v`（`v.val = evalDigits digits.val`）を返し、非数字を含むか桁あふれするなら `none` を返す。 -/
@[step]
theorem decimal_value_spec (digits : Slice Std.U8) :
    decimal_value digits ⦃ r =>
      match r with
      | some v => AllAsciiDigits digits.val ∧ v.val = evalDigits digits.val
      | none => ¬ AllAsciiDigits digits.val ∨ U64.max < evalDigits digits.val ⦄ := by
  unfold decimal_value
  exact decimal_value_loop_spec digits 0#u64 0#usize (Nat.zero_le _)
    (fun j _ hj => False.elim (Nat.not_lt_zero j hj))
    (by
      have h0 : (0#usize).val = 0 := by scalar_tac
      have h0u64 : (0#u64).val = 0 := by scalar_tac
      rw [h0, h0u64, List.take_zero]
      rfl)

/-! 非形式の筋: `decimal_value_spec` に `AllAsciiDigits` と `evalDigits ≤ U64.max` を当てると
`none` の 2 分岐がどちらも矛盾するため `some v` のみが残る。 -/
/-- 全バイトが ASCII 数字かつ 10 進値が `u64::MAX` 以下なら、必ず `some v` でその値を返す。 -/
theorem decimal_value_accepts_in_range (digits : Slice Std.U8)
    (hdig : AllAsciiDigits digits.val) (hbound : evalDigits digits.val ≤ U64.max) :
    decimal_value digits ⦃ r => ∃ v, r = some v ∧ v.val = evalDigits digits.val ⦄ := by
  apply WP.spec_mono (decimal_value_spec digits)
  intro r hr
  cases r with
  | some v => exact ⟨v, rfl, hr.2⟩
  | none =>
    rcases hr with hnd | hov
    · exact False.elim (hnd hdig)
    · exact False.elim (Nat.not_lt_of_ge hbound hov)

/-! 非形式の筋: 非数字を含む入力では `decimal_value_spec` の `some` 分岐が矛盾するため `none` が確定する。 -/
/-- 非数字バイトを含む入力は panic せず必ず `none` を返す。 -/
theorem decimal_value_rejects_non_digit (digits : Slice Std.U8) (hnd : ¬ AllAsciiDigits digits.val) :
    decimal_value digits ⦃ r => r = none ⦄ := by
  apply WP.spec_mono (decimal_value_spec digits)
  intro r hr
  cases r with
  | some _ => exact False.elim (hnd hr.1)
  | none => rfl

/-! 非形式の筋: `U64.max < evalDigits digits.val` の入力では `some v` の `v.val ≤ U64.max` と矛盾するため
`none` が確定する。 -/
/-- 10 進値が `u64::MAX` を超える入力は panic せず必ず `none` を返す。 -/
theorem decimal_value_rejects_overflow (digits : Slice Std.U8) (hov : U64.max < evalDigits digits.val) :
    decimal_value digits ⦃ r => r = none ⦄ := by
  apply WP.spec_mono (decimal_value_spec digits)
  intro r hr
  cases r with
  | some v =>
    have hvle : v.val ≤ U64.max := by scalar_tac
    rw [hr.2] at hvle
    exact False.elim (Nat.not_lt_of_ge hvle hov)
  | none => rfl

/-! 非形式の筋: `decimal_value_spec` の `some` / `none` 両分岐から `r.isSome` との同値性を導く。 -/
/-- `decimal_value` が `some` を返すことと、全バイトが ASCII 数字かつ 10 進値が `u64::MAX` 以下であることは同値。 -/
theorem decimal_value_is_some_iff (digits : Slice Std.U8) :
    decimal_value digits ⦃ r =>
      r.isSome = true ↔ AllAsciiDigits digits.val ∧ evalDigits digits.val ≤ U64.max ⦄ := by
  apply WP.spec_mono (decimal_value_spec digits)
  intro r hr
  cases r with
  | some v =>
    simp only [Option.isSome_some, true_iff]
    refine ⟨hr.1, ?_⟩
    have hvle : v.val ≤ U64.max := by scalar_tac
    rw [← hr.2]
    exact hvle
  | none =>
    simp only [Option.isSome_none, Bool.false_eq_true, false_iff]
    rintro ⟨hdig, hbound⟩
    rcases hr with hnd | hov
    · exact hnd hdig
    · exact Nat.not_lt_of_ge hbound hov

/-! 非形式の筋: 空スライスでは `AllAsciiDigits []` と `evalDigits [] = 0 ≤ U64.max` より `some 0#u64` が確定する。 -/
/-- 空バイト列に対する `decimal_value` は `some 0#u64` を返す。 -/
theorem decimal_value_empty (digits : Slice Std.U8) (h : digits.val = []) :
    decimal_value digits ⦃ r => r = some 0#u64 ⦄ := by
  apply WP.spec_mono (decimal_value_spec digits)
  intro r hr
  cases r with
  | some v =>
    have hv0 : v.val = 0 := by
      rw [hr.2, h]
      rfl
    have heq : v = 0#u64 := UScalar.eq_of_val_eq (by simpa using hv0)
    rw [heq]
  | none =>
    rcases hr with hnd | hov
    · apply False.elim (hnd _)
      intro i hi
      rw [h] at hi
      exact False.elim (Nat.not_lt_zero i hi)
    · rw [h] at hov
      exact False.elim (Nat.not_lt_zero U64.max hov)

/-! 非形式の筋: 先頭に `'0'`（48）を付けても `AllAsciiDigits` と `evalDigits` の値は変わらないため、
`decimal_value` は同じ結果を返す。 -/
/-- 先頭ゼロ正規化: バイト列の先頭に `'0'` を追加しても `decimal_value` の結果は変わらない。 -/
theorem decimal_value_leading_zero (d₁ d₂ : Slice Std.U8) (h : d₂.val = 48#u8 :: d₁.val) :
    (do
      let r₁ ← decimal_value d₁
      let r₂ ← decimal_value d₂
      ok (r₁, r₂)) ⦃ p => p.1 = p.2 ⦄ := by
  step as ⟨ r₁, hr₁ ⟩
  step as ⟨ r₂, hr₂ ⟩
  rw [h, allAsciiDigits_cons_zero_iff, evalDigits_cons_zero] at hr₂
  cases r₁ with
  | some v₁ =>
    cases r₂ with
    | some v₂ =>
      have hveq : v₁.val = v₂.val := by rw [hr₁.2, hr₂.2]
      rw [UScalar.eq_of_val_eq hveq]
    | none =>
      have hv₁le : v₁.val ≤ U64.max := by scalar_tac
      rw [hr₁.2] at hv₁le
      rcases hr₂ with hnd | hov
      · exact False.elim (hnd hr₁.1)
      · exact False.elim (Nat.not_lt_of_ge hv₁le hov)
  | none =>
    cases r₂ with
    | some v₂ =>
      have hv₂le : v₂.val ≤ U64.max := by scalar_tac
      rw [hr₂.2] at hv₂le
      rcases hr₁ with hnd | hov
      · exact False.elim (hnd hr₂.1)
      · exact False.elim (Nat.not_lt_of_ge hv₂le hov)
    | none => rfl

/-! 非形式の筋: `evalDigits digits.val = U64.max` かつ全バイトが数字なら `decimal_value_accepts_in_range` により
`some U64.max` を返し、`evalDigits digits.val = U64.max + 1` なら `decimal_value_rejects_overflow` により `none` を返す。 -/
/-- 境界値: 10 進値がちょうど `u64::MAX` の数字列は `some 18446744073709551615#u64` を返す。 -/
theorem decimal_value_at_u64_max (digits : Slice Std.U8)
    (hdig : AllAsciiDigits digits.val) (hmax : evalDigits digits.val = U64.max) :
    decimal_value digits ⦃ r => r = some (18446744073709551615#u64) ⦄ := by
  apply WP.spec_mono (decimal_value_accepts_in_range digits hdig (Nat.le_of_eq hmax))
  rintro r ⟨v, rfl, hv⟩
  have hveq : v.val = (18446744073709551615#u64).val := by
    rw [hv, hmax]
    scalar_tac
  rw [UScalar.eq_of_val_eq hveq]

/-- 境界値: 10 進値が `u64::MAX + 1` の入力は必ず `none` を返す。 -/
theorem decimal_value_at_u64_max_plus_one (digits : Slice Std.U8)
    (hov : evalDigits digits.val = U64.max + 1) :
    decimal_value digits ⦃ r => r = none ⦄ := by
  apply decimal_value_rejects_overflow digits
  rw [hov]
  exact Nat.lt_succ_self U64.max

end fraktory_domain.attractor.decimal
