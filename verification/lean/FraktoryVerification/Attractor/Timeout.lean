import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.Bytes
import FraktoryVerification.Attractor.Decimal
open Aeneas Aeneas.Std Result

/-!
`Timeout`（`attractor::timeout`）の単位解析（`TimeUnit::parse_bytes`）、単位ミリ秒表（`TimeUnit::millis`）、
量×単位→ミリ秒の桁あふれ検査（`TimeUnit::millis_of`）、最大割切単位選択（`TimeUnit::largest_dividing`）、
および `"amount + unit"` バイト列解析（`Timeout::parse_millis_bytes`）が、どの入力でも panic せず、
Attractor 仕様の構文・単位換算・桁あふれ・ゼロ拒否・書き戻し規則をすべて満たすことを標準 3 公理のみで示す。
-/

namespace fraktory_domain

open attractor.timeout attractor.parse_timeout_error attractor.decimal

/-- 仕様の単位の表（1単位のミリ秒）。Rust の表を参照せず、ここに直接書く。Rust の表を壊すと証明が落ちる。 -/
def unitMillis : TimeUnit → Nat
  | .Millisecond => 1
  | .Second => 1000
  | .Minute => 60000
  | .Hour => 3600000
  | .Day => 86400000

/-- 仕様の単位綴り（正規バイト列）。Rust 側の定数を参照せず直接定義する。 -/
def expectedUnitBytes : TimeUnit → List Std.U8
  | .Millisecond => [109#u8, 115#u8]
  | .Second => [115#u8]
  | .Minute => [109#u8]
  | .Hour => [104#u8]
  | .Day => [100#u8]

private theorem ms_val : MS.val = expectedUnitBytes .Millisecond := by
  simp [MS, expectedUnitBytes]

private theorem s_val : S.val = expectedUnitBytes .Second := by
  simp [S, expectedUnitBytes]

private theorem m_val : M.val = expectedUnitBytes .Minute := by
  simp [M, expectedUnitBytes]

private theorem h_val : H.val = expectedUnitBytes .Hour := by
  simp [H, expectedUnitBytes]

private theorem d_val : D.val = expectedUnitBytes .Day := by
  simp [D, expectedUnitBytes]

private theorem expectedUnitBytes_injective {u₁ u₂ : TimeUnit}
    (h : expectedUnitBytes u₁ = expectedUnitBytes u₂) : u₁ = u₂ := by
  cases u₁ <;> cases u₂ <;> first | rfl | (simp [expectedUnitBytes] at h)

private theorem expectedUnitBytes_ne_nil (u : TimeUnit) : expectedUnitBytes u ≠ [] := by
  cases u <;> simp [expectedUnitBytes]

private theorem expectedUnitBytes_head_not_digit (u : TimeUnit) :
    ∃ h : 0 < (expectedUnitBytes u).length, ¬ IsAsciiDigit (expectedUnitBytes u)[0] := by
  cases u <;> refine ⟨by decide, ?_⟩ <;> simp only [expectedUnitBytes, IsAsciiDigit, List.getElem_cons_zero] <;>
    intro hdig <;> scalar_tac

private theorem unitMillis_pos (u : TimeUnit) : 0 < unitMillis u := by
  cases u <;> decide

private theorem slice_zero_eq_take {α : Type} (l : List α) (n : Nat) :
    l.slice 0 n = l.take n := by
  simp [List.slice]

private theorem allAsciiDigits_take (l : List Std.U8) (n : Nat)
    (hpre : ∀ (j : Nat) (hj : j < l.length), j < n → IsAsciiDigit l[j]) :
    AllAsciiDigits (l.take n) := by
  intro i hi
  have hilt : i < n := by
    have hle : (l.take n).length ≤ n := by simp [List.length_take]
    exact Nat.lt_of_lt_of_le hi hle
  have hilen : i < l.length := by
    have hle : (l.take n).length ≤ l.length := by simp [List.length_take]
    exact Nat.lt_of_lt_of_le hi hle
  rw [List.getElem_take]
  exact hpre i hilen hilt

private theorem take_eq_self_of_all_digits_append {digits rest : List Std.U8}
    (hdig : AllAsciiDigits digits)
    (hhead : ∀ h : 0 < rest.length, ¬ IsAsciiDigit rest[0])
    {n : Nat} (hle : n ≤ (digits ++ rest).length)
    (hpre : ∀ (j : Nat) (hj : j < (digits ++ rest).length), j < n → IsAsciiDigit (digits ++ rest)[j])
    (hstop : ∀ (hlt : n < (digits ++ rest).length), ¬ IsAsciiDigit (digits ++ rest)[n]) :
    n = digits.length := by
  by_cases hlt : n < digits.length
  · have hlt' : n < (digits ++ rest).length := by
      simp only [List.length_append]
      exact Nat.lt_of_lt_of_le hlt (Nat.le_add_right _ _)
    have hnd := hstop hlt'
    rw [List.getElem_append_left hlt] at hnd
    exact False.elim (hnd (hdig n hlt))
  · by_cases hgt : digits.length < n
    · have hlen : digits.length < (digits ++ rest).length := Nat.lt_of_lt_of_le hgt hle
      have hrestpos : 0 < rest.length := by
        simp only [List.length_append] at hlen
        exact Nat.pos_of_ne_zero (fun hz => by rw [hz, Nat.add_zero] at hlen; exact Nat.lt_irrefl _ hlen)
      have hdig0 := hpre digits.length hlen hgt
      simp only [List.getElem_append_right (Nat.le_refl _), Nat.sub_self] at hdig0
      exact False.elim (hhead hrestpos hdig0)
    · exact Nat.le_antisymm (Nat.le_of_not_lt hgt) (Nat.le_of_not_lt hlt)

-- [lean->req~attractor-timeout-millis~1]
/-! 非形式の筋: 全 5 バリアントを場合分けし、`TimeUnit::millis` が `unitMillis` と一致することを確かめる。 -/
/-- `TimeUnit::millis` は panic せず、仕様の表の値を返す。 -/
@[step]
theorem TimeUnit.millis_spec (u : TimeUnit) :
    TimeUnit.millis u ⦃ m => m.val = unitMillis u ⦄ := by
  cases u <;> simp [TimeUnit.millis, unitMillis]

-- [lean->req~attractor-timeout-overflow~1]
-- [lean->req~attractor-timeout-millis~1]
/-! 非形式の筋: `TimeUnit::millis` で得た単位ミリ秒と `amount` の `checked_mul` に `U64.checked_mul_bv_spec` を当て、
`some` なら範囲内と積の一致、`none` なら `U64.max` 超過と `Overflow` を導く。 -/
/-- `TimeUnit::millis_of` は panic しない。量×単位のミリ秒が u64 に収まるなら `Ok` でその値を返し、
収まらないなら必ず `Err(Overflow)` を返す。 -/
@[step]
theorem TimeUnit.millis_of_spec (u : TimeUnit) (amount : Std.U64) :
    TimeUnit.millis_of u amount ⦃ r =>
      match r with
      | .Ok ms => amount.val * unitMillis u ≤ U64.max ∧ ms.val = amount.val * unitMillis u
      | .Err e => U64.max < amount.val * unitMillis u ∧ e = ParseTimeoutError.Overflow ⦄ := by
  unfold TimeUnit.millis_of
  step as ⟨ i, hi ⟩
  have h := U64.checked_mul_bv_spec amount i
  rw [hi] at h
  simp only [lift]
  cases hmul : amount.checked_mul i with
  | none =>
    rw [hmul] at h
    simp only [bind_ok, WP.spec_ok]
    exact ⟨h, trivial⟩
  | some ms =>
    rw [hmul] at h
    simp only [bind_ok, WP.spec_ok]
    exact ⟨h.1, h.2.1⟩

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: `TimeUnit::parse_bytes` は空なら `MissingUnit` を返し、
非空なら `ms` / `s` / `m` / `h` / `d` の 5 定数と `bytes::equal` で順に照合し、
一致すれば対応する `TimeUnit` を `Ok`、いずれにも一致しなければ `UnknownUnit` を返す。 -/
/-- `TimeUnit::parse_bytes` はどのバイト列でも panic せず、正規単位バイト列だけを受理し、
空入力は `MissingUnit`、未知の非空入力は `UnknownUnit` で拒否する。 -/
@[step]
theorem TimeUnit.parse_bytes_spec (bytes : Slice Std.U8) :
    TimeUnit.parse_bytes bytes ⦃ r =>
      match r with
      | .Ok u => bytes.val = expectedUnitBytes u
      | .Err .MissingUnit => bytes.val = []
      | .Err .UnknownUnit => bytes.val ≠ [] ∧ ∀ u, bytes.val ≠ expectedUnitBytes u
      | .Err _ => False ⦄ := by
  unfold TimeUnit.parse_bytes
  step as ⟨ bEmpty, hbEmpty ⟩
  split
  · rename_i hEmpty
    simp only [WP.spec_ok]
    exact List.eq_nil_of_length_eq_zero (hbEmpty.mp hEmpty)
  · rename_i hNotEmpty
    have hne : bytes.val ≠ [] := by
      intro hnil
      apply hNotEmpty
      apply hbEmpty.mpr
      simp [Slice.length, hnil]
    step as ⟨ bMs, hbMs ⟩
    split
    · rename_i hMs
      simp only [WP.spec_ok]
      rw [hbMs.mp hMs, ms_val]
    · rename_i hNotMs
      have hneMs : bytes.val ≠ expectedUnitBytes .Millisecond := by
        intro heq; exact hNotMs (hbMs.mpr (by rw [heq, ms_val]))
      step as ⟨ bS, hbS ⟩
      split
      · rename_i hS
        simp only [WP.spec_ok]
        rw [hbS.mp hS, s_val]
      · rename_i hNotS
        have hneS : bytes.val ≠ expectedUnitBytes .Second := by
          intro heq; exact hNotS (hbS.mpr (by rw [heq, s_val]))
        step as ⟨ bM, hbM ⟩
        split
        · rename_i hM
          simp only [WP.spec_ok]
          rw [hbM.mp hM, m_val]
        · rename_i hNotM
          have hneM : bytes.val ≠ expectedUnitBytes .Minute := by
            intro heq; exact hNotM (hbM.mpr (by rw [heq, m_val]))
          step as ⟨ bH, hbH ⟩
          split
          · rename_i hH
            simp only [WP.spec_ok]
            rw [hbH.mp hH, h_val]
          · rename_i hNotH
            have hneH : bytes.val ≠ expectedUnitBytes .Hour := by
              intro heq; exact hNotH (hbH.mpr (by rw [heq, h_val]))
            step as ⟨ bD, hbD ⟩
            split
            · rename_i hD
              simp only [WP.spec_ok]
              rw [hbD.mp hD, d_val]
            · rename_i hNotD
              have hneD : bytes.val ≠ expectedUnitBytes .Day := by
                intro heq; exact hNotD (hbD.mpr (by rw [heq, d_val]))
              simp only [WP.spec_ok]
              refine ⟨hne, ?_⟩
              intro u
              cases u
              · exact hneMs
              · exact hneS
              · exact hneM
              · exact hneH
              · exact hneD

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: `parse_bytes_spec` に正規単位バイト列を渡すと、`Err` 分岐は非空性と表外条件に矛盾し、
`expectedUnitBytes_injective` から `Ok u` が確定する。 -/
/-- 全 5 種の正規単位バイト列は panic せず必ず対応する `TimeUnit` として受理される。 -/
theorem TimeUnit.parse_bytes_accepts_known (u : TimeUnit) (bytes : Slice Std.U8)
    (heq : bytes.val = expectedUnitBytes u) :
    TimeUnit.parse_bytes bytes ⦃ r => r = .Ok u ⦄ := by
  apply WP.spec_mono (TimeUnit.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok u' =>
    have hbytes : expectedUnitBytes u = expectedUnitBytes u' := by rw [← heq, hr]
    rw [expectedUnitBytes_injective hbytes]
  | Err err =>
    cases err with
    | MissingUnit => exact False.elim (expectedUnitBytes_ne_nil u (by rw [← heq, hr]))
    | UnknownUnit => exact False.elim (hr.2 u heq)
    | _ => exact False.elim hr

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 空スライスでは `Ok u` が `expectedUnitBytes_ne_nil` に、`UnknownUnit` が非空条件に矛盾するため
`MissingUnit` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseTimeoutError.MissingUnit` で拒否される。 -/
theorem TimeUnit.parse_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    TimeUnit.parse_bytes bytes ⦃ r => r = .Err .MissingUnit ⦄ := by
  apply WP.spec_mono (TimeUnit.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok u => exact False.elim (expectedUnitBytes_ne_nil u (by rw [← hr, h]))
  | Err err =>
    cases err with
    | MissingUnit => rfl
    | UnknownUnit => exact False.elim (hr.1 h)
    | _ => exact False.elim hr

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 非空かつ表外の入力では `Ok u` と `MissingUnit` が仮定に矛盾し、`UnknownUnit` のみが残る。 -/
/-- 非空かつ 5 種の正規単位綴りに一致しないバイト列は panic せず必ず `ParseTimeoutError.UnknownUnit` で拒否される。 -/
theorem TimeUnit.parse_bytes_rejects_unknown (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunk : ∀ u, bytes.val ≠ expectedUnitBytes u) :
    TimeUnit.parse_bytes bytes ⦃ r => r = .Err .UnknownUnit ⦄ := by
  apply WP.spec_mono (TimeUnit.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok u => exact False.elim (hunk u hr)
  | Err err =>
    cases err with
    | MissingUnit => exact False.elim (hne hr)
    | UnknownUnit => rfl
    | _ => exact False.elim hr

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 同じ `TimeUnit` に解析される 2 つのスライスはどちらも `expectedUnitBytes u` に一致する。 -/
/-- 単射性: 同じ `TimeUnit` に解析される 2 つのバイト列は一致する。 -/
theorem TimeUnit.parse_bytes_injective (b₁ b₂ : Slice Std.U8) (u : TimeUnit)
    (h₁ : TimeUnit.parse_bytes b₁ = ok (.Ok u))
    (h₂ : TimeUnit.parse_bytes b₂ = ok (.Ok u)) :
    b₁.val = b₂.val := by
  have hs₁ := TimeUnit.parse_bytes_spec b₁
  have hs₂ := TimeUnit.parse_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-timeout-display~2]
/-! 非形式の筋: `largest_dividing` は `Day` → `Hour` → `Minute` → `Second` → `Millisecond` の大きい順に
剰余 `millis % unitMillis u == 0` を判定する。各単位のミリ秒は正なので除算は panic せず、
最初に割り切れた単位が割り切る最大の単位になる（`Millisecond` は `1` なので必ず割り切る）。 -/
/-- `TimeUnit::largest_dividing` はどの `millis` でも panic せず、`millis` を割り切る単位のうち最大のものを返す。 -/
@[step]
theorem TimeUnit.largest_dividing_spec (millis : Std.U64) :
    TimeUnit.largest_dividing millis ⦃ u =>
      millis.val % unitMillis u = 0 ∧
      ∀ u', unitMillis u < unitMillis u' → millis.val % unitMillis u' ≠ 0 ⦄ := by
  unfold TimeUnit.largest_dividing
  step as ⟨ iDay, hiDay ⟩
  have hiDay_nz : iDay ≠ 0#u64 := by intro hz; subst hz; simp [unitMillis] at hiDay
  step as ⟨ rDay, hrDay ⟩
  split
  · rename_i hDay0
    simp only [WP.spec_ok]
    refine ⟨?_, ?_⟩
    · have : rDay.val = 0 := by rw [hDay0]; scalar_tac
      rw [← hiDay, ← hrDay, this]
    · intro u' hlt
      cases u' <;> simp [unitMillis] at hlt
  · rename_i hDayNe
    have hDayMod : millis.val % unitMillis .Day ≠ 0 := by
      intro hz
      apply hDayNe
      apply UScalar.eq_of_val_eq
      rw [hrDay, hiDay, hz]
      scalar_tac
    step as ⟨ iHour, hiHour ⟩
    have hiHour_nz : iHour ≠ 0#u64 := by intro hz; subst hz; simp [unitMillis] at hiHour
    step as ⟨ rHour, hrHour ⟩
    split
    · rename_i hHour0
      simp only [WP.spec_ok]
      refine ⟨?_, ?_⟩
      · have : rHour.val = 0 := by rw [hHour0]; scalar_tac
        rw [← hiHour, ← hrHour, this]
      · intro u' hlt
        cases u' <;> first | exact hDayMod | (simp [unitMillis] at hlt)
    · rename_i hHourNe
      have hHourMod : millis.val % unitMillis .Hour ≠ 0 := by
        intro hz
        apply hHourNe
        apply UScalar.eq_of_val_eq
        rw [hrHour, hiHour, hz]
        scalar_tac
      step as ⟨ iMin, hiMin ⟩
      have hiMin_nz : iMin ≠ 0#u64 := by intro hz; subst hz; simp [unitMillis] at hiMin
      step as ⟨ rMin, hrMin ⟩
      split
      · rename_i hMin0
        simp only [WP.spec_ok]
        refine ⟨?_, ?_⟩
        · have : rMin.val = 0 := by rw [hMin0]; scalar_tac
          rw [← hiMin, ← hrMin, this]
        · intro u' hlt
          cases u' <;> first | exact hDayMod | exact hHourMod | (simp [unitMillis] at hlt)
      · rename_i hMinNe
        have hMinMod : millis.val % unitMillis .Minute ≠ 0 := by
          intro hz
          apply hMinNe
          apply UScalar.eq_of_val_eq
          rw [hrMin, hiMin, hz]
          scalar_tac
        step as ⟨ iSec, hiSec ⟩
        have hiSec_nz : iSec ≠ 0#u64 := by intro hz; subst hz; simp [unitMillis] at hiSec
        step as ⟨ rSec, hrSec ⟩
        split
        · rename_i hSec0
          simp only [WP.spec_ok]
          refine ⟨?_, ?_⟩
          · have : rSec.val = 0 := by rw [hSec0]; scalar_tac
            rw [← hiSec, ← hrSec, this]
          · intro u' hlt
            cases u' <;> first | exact hDayMod | exact hHourMod | exact hMinMod | (simp [unitMillis] at hlt)
        · rename_i hSecNe
          have hSecMod : millis.val % unitMillis .Second ≠ 0 := by
            intro hz
            apply hSecNe
            apply UScalar.eq_of_val_eq
            rw [hrSec, hiSec, hz]
            scalar_tac
          simp only [WP.spec_ok]
          refine ⟨Nat.mod_one millis.val, ?_⟩
          intro u' hlt
          cases u' <;> first | exact hDayMod | exact hHourMod | exact hMinMod | exact hSecMod | (simp [unitMillis] at hlt)

-- [lean->req~attractor-timeout-display~2]
/-! 非形式の筋: `largest_dividing_spec` より `millis.val % unitMillis u = 0` なので、
商×単位ミリ秒は元の `millis.val` に厳密に一致し、`1 ≤ millis.val` なら商も 1 以上になる。 -/
/-- `largest_dividing` が選んだ単位での商は元のミリ秒を厳密に復元し、正のミリ秒に対しては商も 1 以上である。 -/
theorem TimeUnit.largest_dividing_exact_quotient (millis : Std.U64) :
    TimeUnit.largest_dividing millis ⦃ u =>
      (millis.val / unitMillis u) * unitMillis u = millis.val ∧
      (1 ≤ millis.val → 1 ≤ millis.val / unitMillis u) ⦄ := by
  apply WP.spec_mono (TimeUnit.largest_dividing_spec millis)
  rintro u ⟨hmod, _⟩
  have hdiv : (millis.val / unitMillis u) * unitMillis u = millis.val := by
    have hdm := Nat.div_add_mod millis.val (unitMillis u)
    rw [hmod, Nat.add_zero, Nat.mul_comm] at hdm
    exact hdm
  refine ⟨hdiv, ?_⟩
  intro hpos
  by_cases hq0 : millis.val / unitMillis u = 0
  · rw [hq0, Nat.zero_mul] at hdiv
    rw [← hdiv] at hpos
    exact False.elim (Nat.not_lt_zero 0 hpos)
  · exact Nat.pos_of_ne_zero hq0

-- [lean->req~attractor-timeout-syntax~2]
-- [lean->req~attractor-timeout-millis~1]
-- [lean->req~attractor-timeout-overflow~1]
/-! 非形式の筋: `Timeout::parse_millis_bytes` は
1. 空スライス → `Empty`
2. 先頭数字長が 0 → `NotDecimal`
3. 先頭数字列と残り（単位部）に安全に分割（`digit_count ≤ bytes.length` より panic しない）
4. `TimeUnit::parse_bytes` → `MissingUnit` / `UnknownUnit` / `Ok unit`
5. `decimal_value` → `none` なら全桁数字より `U64.max < evalDigits`（よって `U64.max < evalDigits * unitMillis`）で `Overflow`
6. `TimeUnit::millis_of` → `Err Overflow` または `Ok millis`
7. `millis == 0` → `unitMillis ≥ 1` より `evalDigits == 0` で `ZeroAmount`、そうでなければ `Ok millis`（`1 ≤ millis.val`）
の順に判定する。 -/
/-- `Timeout::parse_millis_bytes` はどのバイト列でも panic せず、構文・単位・桁あふれ・ゼロ拒否の全規則を満たす。 -/
@[step]
theorem Timeout.parse_millis_bytes_spec (bytes : Slice Std.U8) :
    Timeout.parse_millis_bytes bytes ⦃ r =>
      match r with
      | .Ok ms =>
        ∃ (d : Nat) (u : TimeUnit),
          0 < d ∧ d ≤ bytes.length ∧
          AllAsciiDigits (bytes.val.take d) ∧
          bytes.val.drop d = expectedUnitBytes u ∧
          0 < evalDigits (bytes.val.take d) ∧
          evalDigits (bytes.val.take d) * unitMillis u ≤ U64.max ∧
          ms.val = evalDigits (bytes.val.take d) * unitMillis u ∧
          1 ≤ ms.val
      | .Err .Empty => bytes.val = []
      | .Err .NotDecimal =>
        bytes.val ≠ [] ∧ ∃ h : 0 < bytes.length, ¬ IsAsciiDigit bytes.val[0]
      | .Err .MissingUnit =>
        bytes.val ≠ [] ∧ AllAsciiDigits bytes.val
      | .Err .UnknownUnit =>
        ∃ (d : Nat),
          0 < d ∧ d < bytes.length ∧
          AllAsciiDigits (bytes.val.take d) ∧
          (∀ h : d < bytes.length, ¬ IsAsciiDigit bytes.val[d]) ∧
          ∀ u, bytes.val.drop d ≠ expectedUnitBytes u
      | .Err .Overflow =>
        ∃ (d : Nat) (u : TimeUnit),
          0 < d ∧ d ≤ bytes.length ∧
          AllAsciiDigits (bytes.val.take d) ∧
          bytes.val.drop d = expectedUnitBytes u ∧
          U64.max < evalDigits (bytes.val.take d) * unitMillis u
      | .Err .ZeroAmount =>
        ∃ (d : Nat) (u : TimeUnit),
          0 < d ∧ d ≤ bytes.length ∧
          AllAsciiDigits (bytes.val.take d) ∧
          bytes.val.drop d = expectedUnitBytes u ∧
          evalDigits (bytes.val.take d) = 0 ⦄ := by
  unfold Timeout.parse_millis_bytes
  step as ⟨ bEmpty, hbEmpty ⟩
  split
  · rename_i hEmpty
    simp only [WP.spec_ok]
    exact List.eq_nil_of_length_eq_zero (hbEmpty.mp hEmpty)
  · rename_i hNotEmpty
    have hne : bytes.val ≠ [] := by
      intro hnil
      apply hNotEmpty
      apply hbEmpty.mpr
      simp [Slice.length, hnil]
    have hlenPos : 0 < bytes.length := by
      exact Nat.pos_of_ne_zero (fun hz => hne (List.eq_nil_of_length_eq_zero hz))
    step as ⟨ digitCount, hdcLe, hdcPre, hdcStop ⟩
    split
    · rename_i hdcZero
      simp only [WP.spec_ok]
      have hdc0 : digitCount.val = 0 := by rw [hdcZero]; scalar_tac
      refine ⟨hne, hlenPos, ?_⟩
      have hlt : digitCount.val < bytes.length := by rw [hdc0]; exact hlenPos
      have hnd := hdcStop hlt
      simpa [hdc0] using hnd
    · rename_i hdcNeZero
      have hdcPos : 0 < digitCount.val := by
        apply Nat.pos_of_ne_zero
        intro hz
        apply hdcNeZero
        exact UScalar.eq_of_val_eq (by simpa using hz)
      have hallTake : AllAsciiDigits (bytes.val.take digitCount.val) :=
        allAsciiDigits_take bytes.val digitCount.val hdcPre
      step as ⟨ amountDigits, hamVal ⟩
      have hamTake : amountDigits.val = bytes.val.take digitCount.val := by
        rw [hamVal, slice_zero_eq_take]
      step as ⟨ unitName, hunVal ⟩
      step as ⟨ unitRes, hunitSpec ⟩
      cases unitRes with
      | Err err =>
        cases err with
        | MissingUnit =>
          simp only [WP.spec_ok]
          dsimp only at hunitSpec
          have hdropNil : bytes.val.drop digitCount.val = [] := by rw [← hunVal, hunitSpec]
          have hge : bytes.length ≤ digitCount.val := by
            have hdl : (bytes.val.drop digitCount.val).length = 0 := by rw [hdropNil]; rfl
            simp only [List.length_drop] at hdl
            exact Nat.le_of_sub_eq_zero hdl
          have heqLen : digitCount.val = bytes.length := Nat.le_antisymm hdcLe hge
          refine ⟨hne, ?_⟩
          intro i hi
          exact hdcPre i hi (by rw [heqLen]; exact hi)
        | UnknownUnit =>
          simp only [WP.spec_ok]
          dsimp only at hunitSpec
          have hdropNe : bytes.val.drop digitCount.val ≠ [] := by
            rw [← hunVal]; exact hunitSpec.1
          have hdcLt : digitCount.val < bytes.length := by
            by_cases hlt : digitCount.val < bytes.length
            · exact hlt
            · exfalso
              apply hdropNe
              exact List.drop_eq_nil_of_le (Nat.le_of_not_lt hlt)
          refine ⟨digitCount.val, hdcPos, hdcLt, hallTake, hdcStop, ?_⟩
          intro u
          rw [← hunVal]
          exact hunitSpec.2 u
        | _ => exact False.elim hunitSpec
      | Ok unit =>
        dsimp only at hunitSpec
        have hdropUnit : bytes.val.drop digitCount.val = expectedUnitBytes unit := by
          rw [← hunVal]; exact hunitSpec
        step as ⟨ decOpt, hdecSpec ⟩
        cases decOpt with
        | none =>
          simp only [WP.spec_ok]
          dsimp only at hdecSpec
          rw [hamTake] at hdecSpec
          rcases hdecSpec with hnd | hov
          · exact False.elim (hnd hallTake)
          · refine ⟨digitCount.val, unit, hdcPos, hdcLe, hallTake, hdropUnit, ?_⟩
            have hupos : 1 ≤ unitMillis unit := unitMillis_pos unit
            have hleMul : evalDigits (bytes.val.take digitCount.val) ≤
                evalDigits (bytes.val.take digitCount.val) * unitMillis unit :=
              Nat.le_mul_of_pos_right _ hupos
            exact Nat.lt_of_lt_of_le hov hleMul
        | some amount =>
          dsimp only at hdecSpec
          rw [hamTake] at hdecSpec
          step as ⟨ msRes, hmsSpec ⟩
          cases msRes with
          | Err err =>
            dsimp only at hmsSpec
            cases err with
            | Overflow =>
              simp only [WP.spec_ok]
              refine ⟨digitCount.val, unit, hdcPos, hdcLe, hallTake, hdropUnit, ?_⟩
              rw [← hdecSpec.2]
              exact hmsSpec.1
            | _ =>
              have hcontr := hmsSpec.2
              cases hcontr
          | Ok millis =>
            dsimp only at hmsSpec
            dsimp only
            split
            · rename_i hms0
              simp only [WP.spec_ok]
              have hval0 : millis.val = 0 := by rw [hms0]; scalar_tac
              have hprod0 : amount.val * unitMillis unit = 0 := by rw [← hmsSpec.2, hval0]
              have ham0 : amount.val = 0 := by
                rcases Nat.mul_eq_zero.mp hprod0 with h0 | hu0
                · exact h0
                · exact False.elim (Nat.ne_of_gt (unitMillis_pos unit) hu0)
              refine ⟨digitCount.val, unit, hdcPos, hdcLe, hallTake, hdropUnit, ?_⟩
              rw [← hdecSpec.2, ham0]
            · rename_i hmsNe0
              simp only [WP.spec_ok]
              have hmsPos : 1 ≤ millis.val := by
                apply Nat.pos_of_ne_zero
                intro hz
                apply hmsNe0
                exact UScalar.eq_of_val_eq (by simpa using hz)
              have hamPos : 0 < evalDigits (bytes.val.take digitCount.val) := by
                rw [← hdecSpec.2]
                by_cases h0 : amount.val = 0
                · rw [h0, Nat.zero_mul] at hmsSpec
                  rw [hmsSpec.2] at hmsPos
                  exact False.elim (Nat.not_lt_zero 0 hmsPos)
                · exact Nat.pos_of_ne_zero h0
              refine ⟨digitCount.val, unit, hdcPos, hdcLe, hallTake, hdropUnit, hamPos, ?_, ?_, hmsPos⟩
              · rw [← hdecSpec.2]; exact hmsSpec.1
              · rw [← hdecSpec.2]; exact hmsSpec.2

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: `parse_millis_bytes_spec` の `Ok ms` 分岐は `1 ≤ ms.val` を直接保証する。 -/
/-- `Timeout::parse_millis_bytes` が `Ok ms` を返すなら必ず `1 ≤ ms.val`（`NonZeroU64::new` が失敗しない）。 -/
theorem Timeout.parse_millis_bytes_ok_positive (bytes : Slice Std.U8) :
    Timeout.parse_millis_bytes bytes ⦃ r =>
      ∀ ms, r = .Ok ms → 1 ≤ ms.val ⦄ := by
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr ms hEq
  subst hEq
  rcases hr with ⟨_, _, _, _, _, _, _, _, _, hpos⟩
  exact hpos

private theorem split_eq_digits_len_of_drop_unit {bytes : Slice Std.U8} {digits rest : List Std.U8}
    (hbytes : bytes.val = digits ++ rest)
    (hdig : AllAsciiDigits digits)
    (hrestPos : 0 < rest.length)
    (hrestHead : ¬ IsAsciiDigit rest[0])
    {d : Nat} (hdle : d ≤ bytes.length)
    (htake : AllAsciiDigits (bytes.val.take d))
    {u' : TimeUnit} (hdrop : bytes.val.drop d = expectedUnitBytes u') :
    d = digits.length := by
  rcases expectedUnitBytes_head_not_digit u' with ⟨huPos, huNd⟩
  apply take_eq_self_of_all_digits_append hdig (fun _ => hrestHead) (by rw [← hbytes]; exact hdle)
  · intro j hj hjd
    have hlenTake : j < (bytes.val.take d).length := by
      rw [List.length_take]
      exact Nat.lt_min.mpr ⟨hjd, by rw [← hbytes] at hj; exact hj⟩
    have h1 := htake j hlenTake
    rw [List.getElem_take] at h1
    simpa [hbytes] using h1
  · intro hlt
    have hltDrop : 0 < (bytes.val.drop d).length := by rw [hdrop]; exact huPos
    have hnd : ¬ IsAsciiDigit (bytes.val.drop d)[0] := by
      simpa [hdrop] using huNd
    simp only [List.getElem_drop, Nat.add_zero] at hnd
    simpa [hbytes] using hnd

private theorem split_eq_digits_len_of_stop {bytes : Slice Std.U8} {digits rest : List Std.U8}
    (hbytes : bytes.val = digits ++ rest)
    (hdig : AllAsciiDigits digits)
    (hrestPos : 0 < rest.length)
    (hrestHead : ¬ IsAsciiDigit rest[0])
    {d : Nat} (hdlt : d < bytes.length)
    (htake : AllAsciiDigits (bytes.val.take d))
    (hstop : ∀ h : d < bytes.length, ¬ IsAsciiDigit bytes.val[d]) :
    d = digits.length := by
  apply take_eq_self_of_all_digits_append hdig (fun _ => hrestHead)
    (by rw [← hbytes]; exact Nat.le_of_lt hdlt)
  · intro j hj hjd
    have hlenTake : j < (bytes.val.take d).length := by
      rw [List.length_take]
      exact Nat.lt_min.mpr ⟨hjd, by rw [← hbytes] at hj; exact hj⟩
    have h1 := htake j hlenTake
    rw [List.getElem_take] at h1
    simpa [hbytes] using h1
  · intro hlt
    have hnd := hstop (by rw [Slice.length, hbytes]; exact hlt)
    simpa [hbytes] using hnd

private theorem not_all_digits_of_non_digit_rest {bytes : Slice Std.U8} {digits rest : List Std.U8}
    (hbytes : bytes.val = digits ++ rest)
    (hrestPos : 0 < rest.length)
    (hrestHead : ¬ IsAsciiDigit rest[0])
    (hall : AllAsciiDigits bytes.val) : False := by
  have hidx : digits.length < bytes.length := by
    simp only [Slice.length, hbytes, List.length_append]
    exact Nat.lt_add_of_pos_right hrestPos
  have hdig0 := hall digits.length hidx
  have hidxApp : digits.length < (digits ++ rest).length := by
    rw [← hbytes]; exact hidx
  have hdigApp : IsAsciiDigit (digits ++ rest)[digits.length] := by
    simpa [hbytes] using hdig0
  simp only [List.getElem_append_right (Nat.le_refl _), Nat.sub_self] at hdigApp
  exact hrestHead hdigApp

private theorem not_non_digit_start_of_digits_append {bytes : Slice Std.U8} {digits rest : List Std.U8}
    (hbytes : bytes.val = digits ++ rest)
    (hdpos : 0 < digits.length)
    (hdig : AllAsciiDigits digits)
    {h0 : 0 < bytes.length}
    (hnd : ¬ IsAsciiDigit bytes.val[0]) : False := by
  have h0App : 0 < (digits ++ rest).length := by
    simp only [List.length_append]
    exact Nat.lt_of_lt_of_le hdpos (Nat.le_add_right _ _)
  have hndApp : ¬ IsAsciiDigit (digits ++ rest)[0] := by
    simpa [hbytes] using hnd
  rw [List.getElem_append_left hdpos] at hndApp
  exact hndApp (hdig 0 hdpos)

-- [lean->req~attractor-timeout-syntax~2]
-- [lean->req~attractor-timeout-millis~1]
/-! 非形式の筋: `digits ++ expectedUnitBytes u` の形では、単位の先頭が非数字であるため
分割位置が `digits.length` に一意確定し、すべてのエラー分岐が仮定と矛盾して `Ok ms` が残る。 -/
/-- 正しい `"digits + unit"` で量が正かつミリ秒が `u64` に収まるバイト列は必ず `Ok` で正確なミリ秒を返す。 -/
theorem Timeout.parse_millis_bytes_accepts_valid (bytes : Slice Std.U8)
    (digits : List Std.U8) (u : TimeUnit)
    (hbytes : bytes.val = digits ++ expectedUnitBytes u)
    (hne : digits ≠ [])
    (hdig : AllAsciiDigits digits)
    (hpos : 0 < evalDigits digits)
    (hbound : evalDigits digits * unitMillis u ≤ U64.max) :
    Timeout.parse_millis_bytes bytes ⦃ r =>
      ∃ ms, r = .Ok ms ∧ ms.val = evalDigits digits * unitMillis u ⦄ := by
  have hdpos : 0 < digits.length :=
    Nat.pos_of_ne_zero (fun hz => hne (List.eq_nil_of_length_eq_zero hz))
  rcases expectedUnitBytes_head_not_digit u with ⟨hheadPos, hheadNd⟩
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok ms =>
    dsimp only at hr
    rcases hr with ⟨d, u', _, hdle, htake, hdrop, _, _, hmsval, _⟩
    have hsplit : d = digits.length :=
      split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
    have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
    have hdropEq : bytes.val.drop d = expectedUnitBytes u := by rw [hbytes, hsplit, List.drop_left]
    have huEq : u' = u := expectedUnitBytes_injective (by rw [← hdrop, hdropEq])
    refine ⟨ms, rfl, ?_⟩
    rw [hmsval, htakeEq, huEq]
  | Err err =>
    cases err with
    | Empty =>
      dsimp only at hr
      rw [hbytes] at hr
      exact False.elim (expectedUnitBytes_ne_nil u (List.append_eq_nil_iff.mp hr).2)
    | NotDecimal =>
      dsimp only at hr
      rcases hr with ⟨_, _, hnd⟩
      exact False.elim (not_non_digit_start_of_digits_append hbytes hdpos hdig hnd)
    | MissingUnit =>
      dsimp only at hr
      exact False.elim (not_all_digits_of_non_digit_rest hbytes hheadPos hheadNd hr.2)
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdlt, htake, hstop, hunk⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_stop hbytes hdig hheadPos hheadNd hdlt htake hstop
      exact False.elim (hunk u (by rw [hbytes, hsplit, List.drop_left]))
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, u', _, hdle, htake, hdrop, hov⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
      have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
      have hdropEq : bytes.val.drop d = expectedUnitBytes u := by rw [hbytes, hsplit, List.drop_left]
      have huEq : u' = u := expectedUnitBytes_injective (by rw [← hdrop, hdropEq])
      rw [htakeEq, huEq] at hov
      exact False.elim (Nat.not_lt_of_ge hbound hov)
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, u', _, hdle, htake, hdrop, hz⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
      have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
      rw [htakeEq] at hz
      rw [hz] at hpos
      exact False.elim (Nat.lt_irrefl 0 hpos)

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 空スライスでは `Empty` 以外のすべての分岐が `bytes.length > 0` を要求して矛盾する。 -/
/-- 空バイト列は panic せず必ず `ParseTimeoutError.Empty` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, _, hdpos, hdle, _⟩
    have hlen : bytes.length = 0 := by simp [Slice.length, h]
    rw [hlen] at hdle
    exact False.elim (Nat.not_lt_zero 0 (Nat.lt_of_lt_of_le hdpos hdle))
  | Err err =>
    cases err with
    | Empty => rfl
    | NotDecimal => exact False.elim (hr.1 h)
    | MissingUnit => exact False.elim (hr.1 h)
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdlt, _⟩
      have hlen : bytes.length = 0 := by simp [Slice.length, h]
      rw [hlen] at hdlt
      exact False.elim (Nat.not_lt_zero d hdlt)
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdpos, hdle, _⟩
      have hlen : bytes.length = 0 := by simp [Slice.length, h]
      rw [hlen] at hdle
      exact False.elim (Nat.not_lt_zero 0 (Nat.lt_of_lt_of_le hdpos hdle))
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdpos, hdle, _⟩
      have hlen : bytes.length = 0 := by simp [Slice.length, h]
      rw [hlen] at hdle
      exact False.elim (Nat.not_lt_zero 0 (Nat.lt_of_lt_of_le hdpos hdle))

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 先頭バイトが非数字の非空スライスでは、`0 < d` と `AllAsciiDigits (take d)` が先頭バイトと矛盾するため
`NotDecimal` のみが残る。 -/
/-- 先頭バイトが ASCII 数字でない非空バイト列は panic せず必ず `ParseTimeoutError.NotDecimal` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_non_digit_start (bytes : Slice Std.U8)
    (h0 : 0 < bytes.length) (hnd : ¬ IsAsciiDigit bytes.val[0]) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .NotDecimal ⦄ := by
  have hne : bytes.val ≠ [] := fun hnil => by
    have hlen : bytes.length = 0 := by simp [Slice.length, hnil]
    rw [hlen] at h0
    exact Nat.lt_irrefl 0 h0
  have hcontraTake : ∀ d, 0 < d → d ≤ bytes.length → AllAsciiDigits (bytes.val.take d) → False := by
    intro d hdpos hdle htake
    have h0take : 0 < (bytes.val.take d).length := by
      rw [List.length_take]
      exact Nat.lt_min.mpr ⟨hdpos, h0⟩
    have hd0 := htake 0 h0take
    rw [List.getElem_take] at hd0
    exact hnd hd0
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, _, hdpos, hdle, htake, _⟩
    exact False.elim (hcontraTake d hdpos hdle htake)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | NotDecimal => rfl
    | MissingUnit => exact False.elim (hnd (hr.2 0 h0))
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, hdpos, hdlt, htake, _⟩
      exact False.elim (hcontraTake d hdpos (Nat.le_of_lt hdlt) htake)
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdpos, hdle, htake, _⟩
      exact False.elim (hcontraTake d hdpos hdle htake)
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdpos, hdle, htake, _⟩
      exact False.elim (hcontraTake d hdpos hdle htake)

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 全バイトが ASCII 数字の非空スライスでは、単位部が存在しないため `MissingUnit` のみが残る。 -/
/-- 非空で全バイトが ASCII 数字（単位なし）の入力は panic せず必ず `ParseTimeoutError.MissingUnit` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_missing_unit (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hall : AllAsciiDigits bytes.val) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .MissingUnit ⦄ := by
  have hcontraDrop : ∀ d u, d ≤ bytes.length → bytes.val.drop d = expectedUnitBytes u → False := by
    intro d u _ hdrop
    rcases expectedUnitBytes_head_not_digit u with ⟨huPos, huNd⟩
    have hltDrop : 0 < (bytes.val.drop d).length := by rw [hdrop]; exact huPos
    have hdlt : d < bytes.length := by
      rw [List.length_drop] at hltDrop
      exact Nat.lt_of_sub_pos hltDrop
    have hnd : ¬ IsAsciiDigit (bytes.val.drop d)[0] := by simpa [hdrop] using huNd
    simp only [List.getElem_drop, Nat.add_zero] at hnd
    exact hnd (hall d hdlt)
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, u, _, hdle, _, hdrop, _⟩
    exact False.elim (hcontraDrop d u hdle hdrop)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | NotDecimal =>
      dsimp only at hr
      rcases hr with ⟨_, h0, hnd⟩
      exact False.elim (hnd (hall 0 h0))
    | MissingUnit => rfl
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdlt, _, hstop, _⟩
      exact False.elim (hstop hdlt (hall d hdlt))
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, u, _, hdle, _, hdrop, _⟩
      exact False.elim (hcontraDrop d u hdle hdrop)
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, u, _, hdle, _, hdrop, _⟩
      exact False.elim (hcontraDrop d u hdle hdrop)

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 量が 0（`evalDigits digits = 0`）かつ有効な単位が続く入力では、
分割位置が `digits.length` に確定し、`Ok` と `Overflow` が `0 * unitMillis = 0` に矛盾して `ZeroAmount` のみが残る。 -/
/-- 量が 0（先頭ゼロの連続を含む）で有効な単位が続く入力は panic せず必ず `ParseTimeoutError.ZeroAmount` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_zero (bytes : Slice Std.U8)
    (digits : List Std.U8) (u : TimeUnit)
    (hbytes : bytes.val = digits ++ expectedUnitBytes u)
    (hne : digits ≠ [])
    (hdig : AllAsciiDigits digits)
    (hzero : evalDigits digits = 0) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .ZeroAmount ⦄ := by
  have hdpos : 0 < digits.length :=
    Nat.pos_of_ne_zero (fun hz => hne (List.eq_nil_of_length_eq_zero hz))
  rcases expectedUnitBytes_head_not_digit u with ⟨hheadPos, hheadNd⟩
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, u', _, hdle, htake, hdrop, hpos, _⟩
    have hsplit : d = digits.length :=
      split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
    have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
    rw [htakeEq, hzero] at hpos
    exact False.elim (Nat.lt_irrefl 0 hpos)
  | Err err =>
    cases err with
    | Empty =>
      dsimp only at hr
      rw [hbytes] at hr
      exact False.elim (expectedUnitBytes_ne_nil u (List.append_eq_nil_iff.mp hr).2)
    | NotDecimal =>
      dsimp only at hr
      rcases hr with ⟨_, _, hnd⟩
      exact False.elim (not_non_digit_start_of_digits_append hbytes hdpos hdig hnd)
    | MissingUnit =>
      dsimp only at hr
      exact False.elim (not_all_digits_of_non_digit_rest hbytes hheadPos hheadNd hr.2)
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdlt, htake, hstop, hunk⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_stop hbytes hdig hheadPos hheadNd hdlt htake hstop
      exact False.elim (hunk u (by rw [hbytes, hsplit, List.drop_left]))
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, u', _, hdle, htake, hdrop, hov⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
      have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
      rw [htakeEq, hzero, Nat.zero_mul] at hov
      exact False.elim (Nat.not_lt_zero U64.max hov)
    | ZeroAmount => rfl

-- [lean->req~attractor-timeout-overflow~1]
/-! 非形式の筋: 量×単位ミリ秒が `U64.max` を超える入力では、分割位置が `digits.length` に確定し、
`Ok` と `ZeroAmount` が矛盾するため `Overflow` のみが残る。 -/
/-- 量または量×単位ミリ秒が `u64::MAX` を超える有効単位の入力は panic せず必ず `ParseTimeoutError.Overflow` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_overflow (bytes : Slice Std.U8)
    (digits : List Std.U8) (u : TimeUnit)
    (hbytes : bytes.val = digits ++ expectedUnitBytes u)
    (hne : digits ≠ [])
    (hdig : AllAsciiDigits digits)
    (hov : U64.max < evalDigits digits * unitMillis u) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .Overflow ⦄ := by
  have hdpos : 0 < digits.length :=
    Nat.pos_of_ne_zero (fun hz => hne (List.eq_nil_of_length_eq_zero hz))
  rcases expectedUnitBytes_head_not_digit u with ⟨hheadPos, hheadNd⟩
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, u', _, hdle, htake, hdrop, _, hbound, _⟩
    have hsplit : d = digits.length :=
      split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
    have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
    have hdropEq : bytes.val.drop d = expectedUnitBytes u := by rw [hbytes, hsplit, List.drop_left]
    have huEq : u' = u := expectedUnitBytes_injective (by rw [← hdrop, hdropEq])
    rw [htakeEq, huEq] at hbound
    exact False.elim (Nat.not_lt_of_ge hbound hov)
  | Err err =>
    cases err with
    | Empty =>
      dsimp only at hr
      rw [hbytes] at hr
      exact False.elim (expectedUnitBytes_ne_nil u (List.append_eq_nil_iff.mp hr).2)
    | NotDecimal =>
      dsimp only at hr
      rcases hr with ⟨_, _, hnd⟩
      exact False.elim (not_non_digit_start_of_digits_append hbytes hdpos hdig hnd)
    | MissingUnit =>
      dsimp only at hr
      exact False.elim (not_all_digits_of_non_digit_rest hbytes hheadPos hheadNd hr.2)
    | UnknownUnit =>
      dsimp only at hr
      rcases hr with ⟨d, _, hdlt, htake, hstop, hunk⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_stop hbytes hdig hheadPos hheadNd hdlt htake hstop
      exact False.elim (hunk u (by rw [hbytes, hsplit, List.drop_left]))
    | Overflow => rfl
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, u', _, hdle, htake, hdrop, hz⟩
      have hsplit : d = digits.length :=
        split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
      have htakeEq : bytes.val.take d = digits := by rw [hbytes, hsplit, List.take_left]
      rw [htakeEq] at hz
      rw [hz, Nat.zero_mul] at hov
      exact False.elim (Nat.not_lt_zero U64.max hov)

-- [lean->req~attractor-timeout-syntax~2]
/-! 非形式の筋: 数字列の後に非数字から始まる未知単位が続く入力では、分割位置が `digits.length` に確定し、
`UnknownUnit` 以外のすべての分岐が仮定と矛盾する。 -/
/-- 非空数字列の直後に非数字から始まる未知単位が続く入力は panic せず必ず `ParseTimeoutError.UnknownUnit` で拒否される。 -/
theorem Timeout.parse_millis_bytes_rejects_unknown_unit (bytes : Slice Std.U8)
    (digits suffix : List Std.U8)
    (hbytes : bytes.val = digits ++ suffix)
    (hneDigits : digits ≠ [])
    (hdig : AllAsciiDigits digits)
    (hhead : ∃ h : 0 < suffix.length, ¬ IsAsciiDigit suffix[0])
    (hunk : ∀ u, suffix ≠ expectedUnitBytes u) :
    Timeout.parse_millis_bytes bytes ⦃ r => r = .Err .UnknownUnit ⦄ := by
  have hdpos : 0 < digits.length :=
    Nat.pos_of_ne_zero (fun hz => hneDigits (List.eq_nil_of_length_eq_zero hz))
  rcases hhead with ⟨hheadPos, hheadNd⟩
  have hsufNe : suffix ≠ [] := fun hnil => by
    rw [hnil] at hheadPos
    exact Nat.lt_irrefl 0 hheadPos
  have hcontraKnown : ∀ d u, d ≤ bytes.length → AllAsciiDigits (bytes.val.take d) →
      bytes.val.drop d = expectedUnitBytes u → False := by
    intro d u hdle htake hdrop
    have hsplit : d = digits.length :=
      split_eq_digits_len_of_drop_unit hbytes hdig hheadPos hheadNd hdle htake hdrop
    have hdropEq : bytes.val.drop d = suffix := by rw [hbytes, hsplit, List.drop_left]
    exact hunk u (by rw [← hdropEq, hdrop])
  apply WP.spec_mono (Timeout.parse_millis_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ =>
    dsimp only at hr
    rcases hr with ⟨d, u, _, hdle, htake, hdrop, _⟩
    exact False.elim (hcontraKnown d u hdle htake hdrop)
  | Err err =>
    cases err with
    | Empty =>
      dsimp only at hr
      rw [hbytes] at hr
      exact False.elim (hsufNe (List.append_eq_nil_iff.mp hr).2)
    | NotDecimal =>
      dsimp only at hr
      rcases hr with ⟨_, _, hnd⟩
      exact False.elim (not_non_digit_start_of_digits_append hbytes hdpos hdig hnd)
    | MissingUnit =>
      dsimp only at hr
      exact False.elim (not_all_digits_of_non_digit_rest hbytes hheadPos hheadNd hr.2)
    | UnknownUnit => rfl
    | Overflow =>
      dsimp only at hr
      rcases hr with ⟨d, u, _, hdle, htake, hdrop, _⟩
      exact False.elim (hcontraKnown d u hdle htake hdrop)
    | ZeroAmount =>
      dsimp only at hr
      rcases hr with ⟨d, u, _, hdle, htake, hdrop, _⟩
      exact False.elim (hcontraKnown d u hdle htake hdrop)

end fraktory_domain
