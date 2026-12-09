import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.Bytes
open Aeneas Aeneas.Std Result

/-!
`ReasoningEffort::parse_bytes` と `ReasoningEffort::as_bytes`（Attractor 仕様の 3 種の推論強度、
`models/attractor/types.qnt` の `ReasoningEffort`）が、どの入力でも panic せず、
仕様の綴り表と完全に一致し、ラウンドトリップ・単射性・全射性・空入力および未知入力の拒否を満たすことを示す。
-/

namespace fraktory_domain.attractor.reasoning_effort

open parse_reasoning_effort_error

/-- 仕様（Attractor §2.6）の正規バイト列。
Rust 側の定数を参照せず直接定義し、Rust 側の綴りが壊れたときに証明が落ちるようにする。 -/
def expectedBytes : ReasoningEffort → List Std.U8
  | .Low => [108#u8, 111#u8, 119#u8]
  | .Medium => [109#u8, 101#u8, 100#u8, 105#u8, 117#u8, 109#u8]
  | .High => [104#u8, 105#u8, 103#u8, 104#u8]

private theorem low_val : LOW.val = expectedBytes .Low := by
  simp [LOW, expectedBytes]

private theorem medium_val : MEDIUM.val = expectedBytes .Medium := by
  simp [MEDIUM, expectedBytes]

private theorem high_val : HIGH.val = expectedBytes .High := by
  simp [HIGH, expectedBytes]

private theorem expectedBytes_injective {e₁ e₂ : ReasoningEffort}
    (h : expectedBytes e₁ = expectedBytes e₂) : e₁ = e₂ := by
  cases e₁ <;> cases e₂ <;> first | rfl | (simp [expectedBytes] at h)

private theorem expectedBytes_ne_nil (e : ReasoningEffort) : expectedBytes e ≠ [] := by
  cases e <;> simp [expectedBytes]

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: 全 3 バリアントを場合分けし、`as_bytes` がそれぞれ対応する `expectedBytes` を
panic せずに返すことを示す。 -/
/-- `ReasoningEffort::as_bytes` は panic せず、仕様の正規バイト列を返す。 -/
@[step]
theorem ReasoningEffort.as_bytes_spec (e : ReasoningEffort) :
    ReasoningEffort.as_bytes e ⦃ s => s.val = expectedBytes e ⦄ := by
  cases e <;> simp [ReasoningEffort.as_bytes, low_val, medium_val, high_val]

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `as_bytes` の出力スライスが等しければその `.val` も等しく、`expectedBytes` の単射性から元のバリアントも一致する。 -/
/-- `ReasoningEffort::as_bytes` は単射である。 -/
theorem ReasoningEffort.as_bytes_injective (e₁ e₂ : ReasoningEffort)
    (h : ReasoningEffort.as_bytes e₁ = ReasoningEffort.as_bytes e₂) : e₁ = e₂ := by
  cases e₁ <;> cases e₂ <;> first | rfl | (
    simp only [ReasoningEffort.as_bytes, ok.injEq] at h
    have hval := congrArg Slice.val h
    simp [LOW, MEDIUM, HIGH] at hval)

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `parse_bytes` は先頭で空スライスなら `Err Empty` を返し、
そうでなければ 3 つの正規定数と `bytes::equal` で順に照合して一致したバリアントを `Ok` で返し、
いずれにも一致しなければ `Err UnlistedName` を返す。 -/
/-- `ReasoningEffort::parse_bytes` はどのバイト列でも panic せず、正規バイト列だけを受理し、
空入力は `Empty`、その他の入力は `UnlistedName` で拒否する。 -/
@[step]
theorem ReasoningEffort.parse_bytes_spec (bytes : Slice Std.U8) :
    ReasoningEffort.parse_bytes bytes ⦃ r =>
      match r with
      | .Ok e => bytes.val = expectedBytes e
      | .Err .Empty => bytes.val = []
      | .Err .UnlistedName => bytes.val ≠ [] ∧ ∀ e, bytes.val ≠ expectedBytes e ⦄ := by
  unfold ReasoningEffort.parse_bytes
  step as ⟨ bEmpty, hbEmpty ⟩
  split
  · rename_i hEmpty
    simp only [WP.spec_ok]
    exact List.eq_nil_of_length_eq_zero (hbEmpty.mp hEmpty)
  · rename_i hNotEmpty
    have hne : bytes.val ≠ [] := by
      intro hnil
      have hlen : bytes.length = 0 := by simp [Slice.length, hnil]
      exact hNotEmpty (hbEmpty.mpr hlen)
    step as ⟨ b1, hb1 ⟩
    split
    · rename_i h1
      simp only [WP.spec_ok]
      rw [hb1.mp h1, low_val]
    · rename_i h1
      step as ⟨ b2, hb2 ⟩
      split
      · rename_i h2
        simp only [WP.spec_ok]
        rw [hb2.mp h2, medium_val]
      · rename_i h2
        step as ⟨ b3, hb3 ⟩
        split
        · rename_i h3
          simp only [WP.spec_ok]
          rw [hb3.mp h3, high_val]
        · rename_i h3
          simp only [WP.spec_ok]
          refine ⟨hne, ?_⟩
          intro e he
          cases e
          · exact h1 (hb1.mpr (by rw [he, low_val]))
          · exact h2 (hb2.mpr (by rw [he, medium_val]))
          · exact h3 (hb3.mpr (by rw [he, high_val]))

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `parse_bytes_spec` に単調性を適用し、`Ok e'` 以外の分岐が `expectedBytes e` の仮定に矛盾することから `e' = e` を導く。 -/
/-- 正規バイト列は panic せず対応する `ReasoningEffort` として必ず受理される。 -/
theorem ReasoningEffort.parse_bytes_accepts_known (e : ReasoningEffort) (bytes : Slice Std.U8)
    (h : bytes.val = expectedBytes e) :
    ReasoningEffort.parse_bytes bytes ⦃ r => r = .Ok e ⦄ := by
  apply WP.spec_mono (ReasoningEffort.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok e' =>
    have heq : expectedBytes e = expectedBytes e' := by rw [← h, hr]
    rw [expectedBytes_injective heq]
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil e (by rw [← h, hr]))
    | UnlistedName => exact False.elim (hr.2 e h)

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `parse_bytes_spec` を空スライスに適用すると、`Ok` と `UnlistedName` はどちらも `bytes.val ≠ []` を要求して矛盾するため `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseReasoningEffortError.Empty` で拒否される。 -/
theorem ReasoningEffort.parse_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    ReasoningEffort.parse_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (ReasoningEffort.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok e => exact False.elim (expectedBytes_ne_nil e (by rw [← hr, h]))
  | Err err =>
    cases err with
    | Empty => rfl
    | UnlistedName => exact False.elim (hr.1 h)

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `parse_bytes_spec` を非空かつ表外のバイト列に適用すると、`Ok` と `Empty` が仮定に矛盾するため `Err UnlistedName` のみが残る。 -/
/-- 非空かつ正規表に無いバイト列は panic せず必ず `ParseReasoningEffortError.UnlistedName` で拒否される。 -/
theorem ReasoningEffort.parse_bytes_rejects_unlisted (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ e, bytes.val ≠ expectedBytes e) :
    ReasoningEffort.parse_bytes bytes ⦃ r => r = .Err .UnlistedName ⦄ := by
  apply WP.spec_mono (ReasoningEffort.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok e => exact False.elim (hunlisted e hr)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | UnlistedName => rfl

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: `as_bytes_spec` で得た正規スライスに `parse_bytes_accepts_known` を適用してラウンドトリップを示す。 -/
/-- 全バリアントについて `parse_bytes (as_bytes e) = Ok e`（ラウンドトリップ）が panic せずに成り立つ。 -/
theorem ReasoningEffort.parse_bytes_roundtrip (e : ReasoningEffort) :
    (do let b ← ReasoningEffort.as_bytes e; ReasoningEffort.parse_bytes b) ⦃ r => r = .Ok e ⦄ := by
  step as ⟨ b, hb ⟩
  exact ReasoningEffort.parse_bytes_accepts_known e b hb

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: 同じ `e` へ受理される 2 つのスライスはどちらも `expectedBytes e` に等しい。 -/
/-- 単射性: 同じ `ReasoningEffort` を返す 2 つのバイト列は一致する。 -/
theorem ReasoningEffort.parse_bytes_injective (b₁ b₂ : Slice Std.U8) (e : ReasoningEffort)
    (h₁ : ReasoningEffort.parse_bytes b₁ = ok (.Ok e))
    (h₂ : ReasoningEffort.parse_bytes b₂ = ok (.Ok e)) :
    b₁.val = b₂.val := by
  have hs₁ := ReasoningEffort.parse_bytes_spec b₁
  have hs₂ := ReasoningEffort.parse_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-reasoning-effort-names~2]
/-! 非形式の筋: 各バリアントに対応する正規バイト列定数を証人として構成し、`parse_bytes_accepts_known` で受理を示す。 -/
/-- 全射性: すべての `ReasoningEffort` に対して、それを返す正規バイト列が存在する。 -/
theorem ReasoningEffort.parse_bytes_surjective (e : ReasoningEffort) :
    ∃ b : Slice Std.U8, ReasoningEffort.parse_bytes b ⦃ r => r = .Ok e ⦄ := by
  cases e
  · exact ⟨LOW, ReasoningEffort.parse_bytes_accepts_known .Low LOW low_val⟩
  · exact ⟨MEDIUM, ReasoningEffort.parse_bytes_accepts_known .Medium MEDIUM medium_val⟩
  · exact ⟨HIGH, ReasoningEffort.parse_bytes_accepts_known .High HIGH high_val⟩

end fraktory_domain.attractor.reasoning_effort
