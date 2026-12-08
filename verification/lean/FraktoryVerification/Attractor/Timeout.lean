import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
Timeout の量×単位→ミリ秒（`TimeUnit::millis_of`）が、どの量と単位でも panic せず、
u64 に収まるなら正しいミリ秒を、収まらないなら必ず `Err(Overflow)` を返すことを示す。
-/

namespace fraktory_domain

open attractor.timeout attractor.parse_timeout_error

/-- 仕様の単位の表（1単位のミリ秒）。Rust の表を参照せず、ここに直接書く。Rust の表を壊すと証明が落ちる。 -/
def unitMillis : TimeUnit → Nat
  | .Millisecond => 1
  | .Second => 1000
  | .Minute => 60000
  | .Hour => 3600000
  | .Day => 86400000

-- [lean->req~attractor-timeout-millis~1]
/-- `TimeUnit::millis` は panic せず、仕様の表の値を返す。 -/
@[step]
theorem TimeUnit.millis_spec (u : TimeUnit) :
    TimeUnit.millis u ⦃ m => m.val = unitMillis u ⦄ := by
  cases u <;> simp [TimeUnit.millis, unitMillis]

-- [lean->req~attractor-timeout-overflow~1]
-- [lean->req~attractor-timeout-millis~1]
/-- `TimeUnit::millis_of` は panic しない。量×単位のミリ秒が u64 に収まるなら `Ok` でその値を返し、
収まらないなら必ず `Err(Overflow)` を返す。 -/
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

end fraktory_domain
