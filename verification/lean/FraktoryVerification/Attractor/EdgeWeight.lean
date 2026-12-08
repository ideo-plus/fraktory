import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
`EdgeWeight` の比較（`Ord::cmp` と `PartialOrd::partial_cmp`）が、どの値でも panic せず、
中の i64 の大小と一致する全順序であることを示す。
-/

namespace fraktory_domain

open attractor.edge_weight

-- [lean->req~attractor-edge-weight-order~1]
/-- `cmp` は panic せず、`lt`、`eq`、`gt` は中の i64 の `<`、`=`、`>` と一致する。 -/
theorem EdgeWeight.cmp_spec (a b : EdgeWeight) :
    EdgeWeight.Insts.CoreCmpOrd.cmp a b ⦃ o =>
      (o = .lt ↔ a.val < b.val) ∧ (o = .eq ↔ a.val = b.val) ∧ (o = .gt ↔ b.val < a.val) ⦄ := by
  simp only [EdgeWeight.Insts.CoreCmpOrd.cmp, core.cmp.impls.OrdI64.cmp, WP.spec_ok]
  refine ⟨?_, ?_, ?_⟩
  · exact compare_lt_iff_lt
  · exact compare_eq_iff_eq
  · exact compare_gt_iff_gt

/-- `cmp` の結果は中の i64 の比較そのもの。下の系はこの形から導く。 -/
theorem EdgeWeight.cmp_eq (a b : EdgeWeight) :
    EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok (compare a.val b.val) := by
  simp [EdgeWeight.Insts.CoreCmpOrd.cmp, core.cmp.impls.OrdI64.cmp]

/-- 反射: 自分自身とは `eq`。 -/
theorem EdgeWeight.cmp_refl (a : EdgeWeight) :
    EdgeWeight.Insts.CoreCmpOrd.cmp a a = ok .eq := by
  simp [EdgeWeight.cmp_eq]

/-- 反対称: `a` と `b` が `lt` であることと、`b` と `a` が `gt` であることは同じ。 -/
theorem EdgeWeight.cmp_antisymm (a b : EdgeWeight) :
    EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok .lt ↔ EdgeWeight.Insts.CoreCmpOrd.cmp b a = ok .gt := by
  simp only [EdgeWeight.cmp_eq, ok.injEq, compare_lt_iff_lt, compare_gt_iff_gt]

/-- 推移: `lt` は連鎖する。 -/
theorem EdgeWeight.cmp_trans (a b c : EdgeWeight)
    (hab : EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok .lt) (hbc : EdgeWeight.Insts.CoreCmpOrd.cmp b c = ok .lt) :
    EdgeWeight.Insts.CoreCmpOrd.cmp a c = ok .lt := by
  simp only [EdgeWeight.cmp_eq, ok.injEq, compare_lt_iff_lt] at *
  exact Int.lt_trans hab hbc

-- [lean->req~attractor-edge-weight-order~1]
/-- 全順序: どの2つも、`lt`、`eq`、`gt` のちょうど1つになる。 -/
theorem EdgeWeight.cmp_total (a b : EdgeWeight) :
    (EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok .lt ∧ a.val < b.val) ∨
    (EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok .eq ∧ a.val = b.val) ∨
    (EdgeWeight.Insts.CoreCmpOrd.cmp a b = ok .gt ∧ b.val < a.val) := by
  simp only [EdgeWeight.cmp_eq, ok.injEq, compare_lt_iff_lt, compare_eq_iff_eq, compare_gt_iff_gt]
  rcases lt_trichotomy a.val b.val with h | h | h
  · exact Or.inl ⟨h, h⟩
  · exact Or.inr (Or.inl ⟨h, h⟩)
  · exact Or.inr (Or.inr ⟨h, h⟩)

/-- `partial_cmp` は panic せず、`some (cmp a b)` を返す。 -/
theorem EdgeWeight.partial_cmp_spec (a b : EdgeWeight) :
    EdgeWeight.Insts.CoreCmpPartialOrdEdgeWeight.partial_cmp a b = ok (some (compare a.val b.val)) := by
  simp [EdgeWeight.Insts.CoreCmpPartialOrdEdgeWeight.partial_cmp, EdgeWeight.cmp_eq]

end fraktory_domain
