import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
`MaxRetries::total_attempts`（最初の実行を含めた総実行回数）が、どの値でも panic せず、
試す回数 + 1 を返すことを示す。u32::MAX でも u64 で桁あふれしない。
-/

namespace fraktory_domain

open attractor.max_retries

-- [lean->req~attractor-max-retries-total-attempts~1]
/-- `total_attempts` は panic せず、試す回数 + 1 を返す。値は 1 以上 2^32 以下。 -/
theorem MaxRetries.total_attempts_spec (m : MaxRetries) :
    MaxRetries.total_attempts m ⦃ n => n.val = m.val + 1 ∧ 1 ≤ n.val ∧ n.val ≤ 4294967296 ⦄ := by
  unfold MaxRetries.total_attempts
  simp only [lift]
  step as ⟨ n, hn ⟩
  have hm : m.val ≤ 4294967295 := by scalar_tac
  simp only [core.convert.num.FromU64U32.from_val_eq] at hn
  refine ⟨hn, ?_, ?_⟩
  · rw [hn]
    exact Nat.le_add_left 1 m.val
  · rw [hn]
    exact Nat.add_le_add_right hm 1

-- [lean->req~attractor-max-retries-total-attempts~1]
/-- u32::MAX でも panic せず、4294967296 を返す。 -/
theorem MaxRetries.total_attempts_at_u32_max :
    MaxRetries.total_attempts (4294967295#u32) ⦃ n => n.val = 4294967296 ⦄ := by
  apply WP.spec_mono (MaxRetries.total_attempts_spec (4294967295#u32))
  intro n hn
  exact hn.1

end fraktory_domain
