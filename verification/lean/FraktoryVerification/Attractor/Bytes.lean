import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
`attractor::bytes::equal`（バイト列の完全一致判定）がどの入力でも panic せず、
2 つのスライスのバイト列が等しいときだけ `true` を返すことを示す。
-/

namespace fraktory_domain.attractor.bytes

private theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

/-! 非形式の筋: `equal_loop` は同じ長さの 2 つのスライスを添字 `index` から順に比べ、
異なるバイトを見つけたら `false`、末尾まで一致すれば `true` を返す。
ループ不変条件は「`index` より前の要素が一致している」。 -/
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

/-! 非形式の筋: `equal` は長さが異なれば即座に `false` を返し、
等しければ `equal_loop` を `0` から走らせる。 -/
/-- `equal` は panic せず、2 つのバイト列が等しいときだけ `true` を返す。 -/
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

end fraktory_domain.attractor.bytes
