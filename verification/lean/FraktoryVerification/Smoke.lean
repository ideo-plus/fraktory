import FraktoryVerification.Generated.FraktoryVerificationSmoke
open Aeneas Aeneas.Std Result

/-!
ダミーの検証対象 `BoundedCounter` について、値が上限以下という不変条件を、
`new` が成り立たせ、`add` と `reset` が保つことを示す。
-/

namespace fraktory_verification_smoke

/-- 不変条件: 値は上限以下。 -/
def BoundedCounter.Inv (c : BoundedCounter) : Prop := c.count.val ≤ c.limit.val

/-- `new` は panic せず、値 0 で不変条件を満たすカウンターを返す。 -/
theorem BoundedCounter.new_spec (limit : Std.U32) :
    BoundedCounter.new limit ⦃ c => c.Inv ∧ c.count.val = 0 ∧ c.limit = limit ⦄ := by
  simp [BoundedCounter.new, BoundedCounter.Inv]

/-- 不変条件のもとで `add` は panic せず、上限を変えず、不変条件を保つ。
`true` を返すのは足しても上限を超えないときだけで、`false` のときは何も変えない。 -/
theorem BoundedCounter.add_spec (c : BoundedCounter) (delta : Std.U32) (h : c.Inv) :
    c.add delta ⦃ added c' =>
      c'.Inv ∧ c'.limit = c.limit ∧
      (added = true ↔ delta.val ≤ c.limit.val - c.count.val) ∧
      (added = true → c'.count.val = c.count.val + delta.val) ∧
      (added = false → c' = c) ⦄ := by
  unfold BoundedCounter.Inv at *
  unfold BoundedCounter.add
  step as ⟨ room, hroom ⟩
  split
  · step as ⟨ sum, hsum ⟩
    simp_all
    omega
  · simp_all

/-- `reset` は panic せず、上限を変えずに値を 0 に戻すので、不変条件を満たす。 -/
theorem BoundedCounter.reset_spec (c : BoundedCounter) :
    c.reset ⦃ c' => c'.Inv ∧ c'.count.val = 0 ∧ c'.limit = c.limit ⦄ := by
  simp [BoundedCounter.reset, BoundedCounter.Inv]

end fraktory_verification_smoke
