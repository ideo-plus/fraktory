import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.Bytes
open Aeneas Aeneas.Std Result

/-!
`FidelityMode::parse_bytes` と `FidelityMode::as_bytes`（Attractor 仕様の 6 種の忠実度モード、
`models/attractor/types.qnt` の `FidelityMode`）が、どの入力でも panic せず、
仕様の綴り表と完全に一致し、ラウンドトリップ・単射性・全射性・空入力および未知入力の拒否を満たすことを示す。
-/

namespace fraktory_domain.attractor.fidelity_mode

open parse_fidelity_mode_error

/-- 仕様（Attractor §5.4）の正規バイト列。
Rust 側の定数を参照せず直接定義し、Rust 側の綴りが壊れたときに証明が落ちるようにする。 -/
def expectedBytes : FidelityMode → List Std.U8
  | .Full => [102#u8, 117#u8, 108#u8, 108#u8]
  | .Truncate => [116#u8, 114#u8, 117#u8, 110#u8, 99#u8, 97#u8, 116#u8, 101#u8]
  | .Compact => [99#u8, 111#u8, 109#u8, 112#u8, 97#u8, 99#u8, 116#u8]
  | .SummaryLow => [115#u8, 117#u8, 109#u8, 109#u8, 97#u8, 114#u8, 121#u8, 58#u8, 108#u8, 111#u8, 119#u8]
  | .SummaryMedium => [115#u8, 117#u8, 109#u8, 109#u8, 97#u8, 114#u8, 121#u8, 58#u8, 109#u8, 101#u8, 100#u8, 105#u8, 117#u8, 109#u8]
  | .SummaryHigh => [115#u8, 117#u8, 109#u8, 109#u8, 97#u8, 114#u8, 121#u8, 58#u8, 104#u8, 105#u8, 103#u8, 104#u8]

private theorem full_val : FULL.val = expectedBytes .Full := by
  simp [FULL, expectedBytes]

private theorem truncate_val : TRUNCATE.val = expectedBytes .Truncate := by
  simp [TRUNCATE, expectedBytes]

private theorem compact_val : COMPACT.val = expectedBytes .Compact := by
  simp [COMPACT, expectedBytes]

private theorem summary_low_val : SUMMARY_LOW.val = expectedBytes .SummaryLow := by
  simp [SUMMARY_LOW, expectedBytes]

private theorem summary_medium_val : SUMMARY_MEDIUM.val = expectedBytes .SummaryMedium := by
  simp [SUMMARY_MEDIUM, expectedBytes]

private theorem summary_high_val : SUMMARY_HIGH.val = expectedBytes .SummaryHigh := by
  simp [SUMMARY_HIGH, expectedBytes]

private theorem expectedBytes_injective {m₁ m₂ : FidelityMode}
    (h : expectedBytes m₁ = expectedBytes m₂) : m₁ = m₂ := by
  cases m₁ <;> cases m₂ <;> first | rfl | (simp [expectedBytes] at h)

private theorem expectedBytes_ne_nil (m : FidelityMode) : expectedBytes m ≠ [] := by
  cases m <;> simp [expectedBytes]

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: 全 6 バリアントを場合分けし、`as_bytes` がそれぞれ対応する `expectedBytes` を
panic せずに返すことを示す。 -/
/-- `FidelityMode::as_bytes` は panic せず、仕様の正規バイト列を返す。 -/
@[step]
theorem FidelityMode.as_bytes_spec (m : FidelityMode) :
    FidelityMode.as_bytes m ⦃ s => s.val = expectedBytes m ⦄ := by
  cases m <;> simp [FidelityMode.as_bytes, full_val, truncate_val, compact_val,
    summary_low_val, summary_medium_val, summary_high_val]

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `as_bytes` の出力スライスが等しければその `.val` も等しく、`expectedBytes` の単射性から元のバリアントも一致する。 -/
/-- `FidelityMode::as_bytes` は単射である。 -/
theorem FidelityMode.as_bytes_injective (m₁ m₂ : FidelityMode)
    (h : FidelityMode.as_bytes m₁ = FidelityMode.as_bytes m₂) : m₁ = m₂ := by
  cases m₁ <;> cases m₂ <;> first | rfl | (
    simp only [FidelityMode.as_bytes, ok.injEq] at h
    have hval := congrArg Slice.val h
    simp [FULL, TRUNCATE, COMPACT, SUMMARY_LOW, SUMMARY_MEDIUM, SUMMARY_HIGH] at hval)

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `parse_bytes` は先頭で空スライスなら `Err Empty` を返し、
そうでなければ 6 つの正規定数と `bytes::equal` で順に照合して一致したバリアントを `Ok` で返し、
いずれにも一致しなければ `Err UnlistedName` を返す。 -/
/-- `FidelityMode::parse_bytes` はどのバイト列でも panic せず、正規バイト列だけを受理し、
空入力は `Empty`、その他の入力は `UnlistedName` で拒否する。 -/
@[step]
theorem FidelityMode.parse_bytes_spec (bytes : Slice Std.U8) :
    FidelityMode.parse_bytes bytes ⦃ r =>
      match r with
      | .Ok m => bytes.val = expectedBytes m
      | .Err .Empty => bytes.val = []
      | .Err .UnlistedName => bytes.val ≠ [] ∧ ∀ m, bytes.val ≠ expectedBytes m ⦄ := by
  unfold FidelityMode.parse_bytes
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
      rw [hb1.mp h1, full_val]
    · rename_i h1
      step as ⟨ b2, hb2 ⟩
      split
      · rename_i h2
        simp only [WP.spec_ok]
        rw [hb2.mp h2, truncate_val]
      · rename_i h2
        step as ⟨ b3, hb3 ⟩
        split
        · rename_i h3
          simp only [WP.spec_ok]
          rw [hb3.mp h3, compact_val]
        · rename_i h3
          step as ⟨ b4, hb4 ⟩
          split
          · rename_i h4
            simp only [WP.spec_ok]
            rw [hb4.mp h4, summary_low_val]
          · rename_i h4
            step as ⟨ b5, hb5 ⟩
            split
            · rename_i h5
              simp only [WP.spec_ok]
              rw [hb5.mp h5, summary_medium_val]
            · rename_i h5
              step as ⟨ b6, hb6 ⟩
              split
              · rename_i h6
                simp only [WP.spec_ok]
                rw [hb6.mp h6, summary_high_val]
              · rename_i h6
                simp only [WP.spec_ok]
                refine ⟨hne, ?_⟩
                intro m hm
                cases m
                · exact h1 (hb1.mpr (by rw [hm, full_val]))
                · exact h2 (hb2.mpr (by rw [hm, truncate_val]))
                · exact h3 (hb3.mpr (by rw [hm, compact_val]))
                · exact h4 (hb4.mpr (by rw [hm, summary_low_val]))
                · exact h5 (hb5.mpr (by rw [hm, summary_medium_val]))
                · exact h6 (hb6.mpr (by rw [hm, summary_high_val]))

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `parse_bytes_spec` に単調性を適用し、`Ok m'` 以外の分岐が `expectedBytes m` の仮定に矛盾することから `m' = m` を導く。 -/
/-- 正規バイト列は panic せず対応する `FidelityMode` として必ず受理される。 -/
theorem FidelityMode.parse_bytes_accepts_known (m : FidelityMode) (bytes : Slice Std.U8)
    (h : bytes.val = expectedBytes m) :
    FidelityMode.parse_bytes bytes ⦃ r => r = .Ok m ⦄ := by
  apply WP.spec_mono (FidelityMode.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok m' =>
    have heq : expectedBytes m = expectedBytes m' := by rw [← h, hr]
    rw [expectedBytes_injective heq]
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil m (by rw [← h, hr]))
    | UnlistedName => exact False.elim (hr.2 m h)

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `parse_bytes_spec` を空スライスに適用すると、`Ok` と `UnlistedName` はどちらも `bytes.val ≠ []` を要求して矛盾するため `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseFidelityModeError.Empty` で拒否される。 -/
theorem FidelityMode.parse_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    FidelityMode.parse_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (FidelityMode.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok m => exact False.elim (expectedBytes_ne_nil m (by rw [← hr, h]))
  | Err err =>
    cases err with
    | Empty => rfl
    | UnlistedName => exact False.elim (hr.1 h)

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `parse_bytes_spec` を非空かつ表外のバイト列に適用すると、`Ok` と `Empty` が仮定に矛盾するため `Err UnlistedName` のみが残る。 -/
/-- 非空かつ正規表に無いバイト列は panic せず必ず `ParseFidelityModeError.UnlistedName` で拒否される。 -/
theorem FidelityMode.parse_bytes_rejects_unlisted (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ m, bytes.val ≠ expectedBytes m) :
    FidelityMode.parse_bytes bytes ⦃ r => r = .Err .UnlistedName ⦄ := by
  apply WP.spec_mono (FidelityMode.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok m => exact False.elim (hunlisted m hr)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | UnlistedName => rfl

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: `as_bytes_spec` で得た正規スライスに `parse_bytes_accepts_known` を適用してラウンドトリップを示す。 -/
/-- 全バリアントについて `parse_bytes (as_bytes m) = Ok m`（ラウンドトリップ）が panic せずに成り立つ。 -/
theorem FidelityMode.parse_bytes_roundtrip (m : FidelityMode) :
    (do let b ← FidelityMode.as_bytes m; FidelityMode.parse_bytes b) ⦃ r => r = .Ok m ⦄ := by
  step as ⟨ b, hb ⟩
  exact FidelityMode.parse_bytes_accepts_known m b hb

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: 同じ `m` へ受理される 2 つのスライスはどちらも `expectedBytes m` に等しい。 -/
/-- 単射性: 同じ `FidelityMode` を返す 2 つのバイト列は一致する。 -/
theorem FidelityMode.parse_bytes_injective (b₁ b₂ : Slice Std.U8) (m : FidelityMode)
    (h₁ : FidelityMode.parse_bytes b₁ = ok (.Ok m))
    (h₂ : FidelityMode.parse_bytes b₂ = ok (.Ok m)) :
    b₁.val = b₂.val := by
  have hs₁ := FidelityMode.parse_bytes_spec b₁
  have hs₂ := FidelityMode.parse_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-fidelity-mode-names~1]
/-! 非形式の筋: 各バリアントに対応する正規バイト列定数を証人として構成し、`parse_bytes_accepts_known` で受理を示す。 -/
/-- 全射性: すべての `FidelityMode` に対して、それを返す正規バイト列が存在する。 -/
theorem FidelityMode.parse_bytes_surjective (m : FidelityMode) :
    ∃ b : Slice Std.U8, FidelityMode.parse_bytes b ⦃ r => r = .Ok m ⦄ := by
  cases m
  · exact ⟨FULL, FidelityMode.parse_bytes_accepts_known .Full FULL full_val⟩
  · exact ⟨TRUNCATE, FidelityMode.parse_bytes_accepts_known .Truncate TRUNCATE truncate_val⟩
  · exact ⟨COMPACT, FidelityMode.parse_bytes_accepts_known .Compact COMPACT compact_val⟩
  · exact ⟨SUMMARY_LOW, FidelityMode.parse_bytes_accepts_known .SummaryLow SUMMARY_LOW summary_low_val⟩
  · exact ⟨SUMMARY_MEDIUM, FidelityMode.parse_bytes_accepts_known .SummaryMedium SUMMARY_MEDIUM summary_medium_val⟩
  · exact ⟨SUMMARY_HIGH, FidelityMode.parse_bytes_accepts_known .SummaryHigh SUMMARY_HIGH summary_high_val⟩

end fraktory_domain.attractor.fidelity_mode
