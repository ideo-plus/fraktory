import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.Bytes
open Aeneas Aeneas.Std Result

/-!
`StageStatus::parse_bytes` と `StageStatus::as_bytes`（Attractor 仕様の 5 種の段階結果、
`models/attractor/types.qnt` の `StageStatus`）が、どの入力でも panic せず、
仕様の綴り表と完全に一致し、ラウンドトリップ・単射性・全射性・空入力および未知入力の拒否を満たすことを示す。
-/

namespace fraktory_domain.attractor.stage_status

open parse_stage_status_error

/-- 仕様（Attractor §5.2・付録 C）の正規バイト列。
Rust 側の定数を参照せず直接定義し、Rust 側の綴りが壊れたときに証明が落ちるようにする。 -/
def expectedBytes : StageStatus → List Std.U8
  | .Success => [115#u8, 117#u8, 99#u8, 99#u8, 101#u8, 115#u8, 115#u8]
  | .PartialSuccess => [112#u8, 97#u8, 114#u8, 116#u8, 105#u8, 97#u8, 108#u8, 95#u8, 115#u8, 117#u8, 99#u8, 99#u8, 101#u8, 115#u8, 115#u8]
  | .Retry => [114#u8, 101#u8, 116#u8, 114#u8, 121#u8]
  | .Fail => [102#u8, 97#u8, 105#u8, 108#u8]
  | .Skipped => [115#u8, 107#u8, 105#u8, 112#u8, 112#u8, 101#u8, 100#u8]

private theorem success_val : SUCCESS.val = expectedBytes .Success := by
  simp [SUCCESS, expectedBytes]

private theorem partial_success_val : PARTIAL_SUCCESS.val = expectedBytes .PartialSuccess := by
  simp [PARTIAL_SUCCESS, expectedBytes]

private theorem retry_val : RETRY.val = expectedBytes .Retry := by
  simp [RETRY, expectedBytes]

private theorem fail_val : FAIL.val = expectedBytes .Fail := by
  simp [FAIL, expectedBytes]

private theorem skipped_val : SKIPPED.val = expectedBytes .Skipped := by
  simp [SKIPPED, expectedBytes]

private theorem expectedBytes_injective {s₁ s₂ : StageStatus}
    (h : expectedBytes s₁ = expectedBytes s₂) : s₁ = s₂ := by
  cases s₁ <;> cases s₂ <;> first | rfl | (simp [expectedBytes] at h)

private theorem expectedBytes_ne_nil (s : StageStatus) : expectedBytes s ≠ [] := by
  cases s <;> simp [expectedBytes]

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: 全 5 バリアントを場合分けし、`as_bytes` がそれぞれ対応する `expectedBytes` を
panic せずに返すことを示す。 -/
/-- `StageStatus::as_bytes` は panic せず、仕様の正規バイト列を返す。 -/
@[step]
theorem StageStatus.as_bytes_spec (s : StageStatus) :
    StageStatus.as_bytes s ⦃ b => b.val = expectedBytes s ⦄ := by
  cases s <;> simp [StageStatus.as_bytes, success_val, partial_success_val, retry_val, fail_val, skipped_val]

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `as_bytes` の出力スライスが等しければその `.val` も等しく、`expectedBytes` の単射性から元のバリアントも一致する。 -/
/-- `StageStatus::as_bytes` は単射である。 -/
theorem StageStatus.as_bytes_injective (s₁ s₂ : StageStatus)
    (h : StageStatus.as_bytes s₁ = StageStatus.as_bytes s₂) : s₁ = s₂ := by
  cases s₁ <;> cases s₂ <;> first | rfl | (
    simp only [StageStatus.as_bytes, ok.injEq] at h
    have hval := congrArg Slice.val h
    simp [SUCCESS, PARTIAL_SUCCESS, RETRY, FAIL, SKIPPED] at hval)

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `parse_bytes` は先頭で空スライスなら `Err Empty` を返し、
そうでなければ 5 つの正規定数と `bytes::equal` で順に照合して一致したバリアントを `Ok` で返し、
いずれにも一致しなければ `Err UnlistedName` を返す。 -/
/-- `StageStatus::parse_bytes` はどのバイト列でも panic せず、正規バイト列だけを受理し、
空入力は `Empty`、その他の入力は `UnlistedName` で拒否する。 -/
@[step]
theorem StageStatus.parse_bytes_spec (bytes : Slice Std.U8) :
    StageStatus.parse_bytes bytes ⦃ r =>
      match r with
      | .Ok s => bytes.val = expectedBytes s
      | .Err .Empty => bytes.val = []
      | .Err .UnlistedName => bytes.val ≠ [] ∧ ∀ s, bytes.val ≠ expectedBytes s ⦄ := by
  unfold StageStatus.parse_bytes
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
      rw [hb1.mp h1, success_val]
    · rename_i h1
      step as ⟨ b2, hb2 ⟩
      split
      · rename_i h2
        simp only [WP.spec_ok]
        rw [hb2.mp h2, partial_success_val]
      · rename_i h2
        step as ⟨ b3, hb3 ⟩
        split
        · rename_i h3
          simp only [WP.spec_ok]
          rw [hb3.mp h3, retry_val]
        · rename_i h3
          step as ⟨ b4, hb4 ⟩
          split
          · rename_i h4
            simp only [WP.spec_ok]
            rw [hb4.mp h4, fail_val]
          · rename_i h4
            step as ⟨ b5, hb5 ⟩
            split
            · rename_i h5
              simp only [WP.spec_ok]
              rw [hb5.mp h5, skipped_val]
            · rename_i h5
              simp only [WP.spec_ok]
              refine ⟨hne, ?_⟩
              intro s hs
              cases s
              · exact h1 (hb1.mpr (by rw [hs, success_val]))
              · exact h2 (hb2.mpr (by rw [hs, partial_success_val]))
              · exact h3 (hb3.mpr (by rw [hs, retry_val]))
              · exact h4 (hb4.mpr (by rw [hs, fail_val]))
              · exact h5 (hb5.mpr (by rw [hs, skipped_val]))

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `parse_bytes_spec` に単調性を適用し、`Ok s'` 以外の分岐が `expectedBytes s` の仮定に矛盾することから `s' = s` を導く。 -/
/-- 正規バイト列は panic せず対応する `StageStatus` として必ず受理される。 -/
theorem StageStatus.parse_bytes_accepts_known (s : StageStatus) (bytes : Slice Std.U8)
    (h : bytes.val = expectedBytes s) :
    StageStatus.parse_bytes bytes ⦃ r => r = .Ok s ⦄ := by
  apply WP.spec_mono (StageStatus.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok s' =>
    have heq : expectedBytes s = expectedBytes s' := by rw [← h, hr]
    rw [expectedBytes_injective heq]
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil s (by rw [← h, hr]))
    | UnlistedName => exact False.elim (hr.2 s h)

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `parse_bytes_spec` を空スライスに適用すると、`Ok` と `UnlistedName` はどちらも `bytes.val ≠ []` を要求して矛盾するため `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseStageStatusError.Empty` で拒否される。 -/
theorem StageStatus.parse_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    StageStatus.parse_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (StageStatus.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok s => exact False.elim (expectedBytes_ne_nil s (by rw [← hr, h]))
  | Err err =>
    cases err with
    | Empty => rfl
    | UnlistedName => exact False.elim (hr.1 h)

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `parse_bytes_spec` を非空かつ表外のバイト列に適用すると、`Ok` と `Empty` が仮定に矛盾するため `Err UnlistedName` のみが残る。 -/
/-- 非空かつ正規表に無いバイト列は panic せず必ず `ParseStageStatusError.UnlistedName` で拒否される。 -/
theorem StageStatus.parse_bytes_rejects_unlisted (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ s, bytes.val ≠ expectedBytes s) :
    StageStatus.parse_bytes bytes ⦃ r => r = .Err .UnlistedName ⦄ := by
  apply WP.spec_mono (StageStatus.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok s => exact False.elim (hunlisted s hr)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | UnlistedName => rfl

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: `as_bytes_spec` で得た正規スライスに `parse_bytes_accepts_known` を適用してラウンドトリップを示す。 -/
/-- 全バリアントについて `parse_bytes (as_bytes s) = Ok s`（ラウンドトリップ）が panic せずに成り立つ。 -/
theorem StageStatus.parse_bytes_roundtrip (s : StageStatus) :
    (do let b ← StageStatus.as_bytes s; StageStatus.parse_bytes b) ⦃ r => r = .Ok s ⦄ := by
  step as ⟨ b, hb ⟩
  exact StageStatus.parse_bytes_accepts_known s b hb

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: 同じ `s` へ受理される 2 つのスライスはどちらも `expectedBytes s` に等しい。 -/
/-- 単射性: 同じ `StageStatus` を返す 2 つのバイト列は一致する。 -/
theorem StageStatus.parse_bytes_injective (b₁ b₂ : Slice Std.U8) (s : StageStatus)
    (h₁ : StageStatus.parse_bytes b₁ = ok (.Ok s))
    (h₂ : StageStatus.parse_bytes b₂ = ok (.Ok s)) :
    b₁.val = b₂.val := by
  have hs₁ := StageStatus.parse_bytes_spec b₁
  have hs₂ := StageStatus.parse_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-stage-status-names~2]
/-! 非形式の筋: 各バリアントに対応する正規バイト列定数を証人として構成し、`parse_bytes_accepts_known` で受理を示す。 -/
/-- 全射性: すべての `StageStatus` に対して、それを返す正規バイト列が存在する。 -/
theorem StageStatus.parse_bytes_surjective (s : StageStatus) :
    ∃ b : Slice Std.U8, StageStatus.parse_bytes b ⦃ r => r = .Ok s ⦄ := by
  cases s
  · exact ⟨SUCCESS, StageStatus.parse_bytes_accepts_known .Success SUCCESS success_val⟩
  · exact ⟨PARTIAL_SUCCESS, StageStatus.parse_bytes_accepts_known .PartialSuccess PARTIAL_SUCCESS partial_success_val⟩
  · exact ⟨RETRY, StageStatus.parse_bytes_accepts_known .Retry RETRY retry_val⟩
  · exact ⟨FAIL, StageStatus.parse_bytes_accepts_known .Fail FAIL fail_val⟩
  · exact ⟨SKIPPED, StageStatus.parse_bytes_accepts_known .Skipped SKIPPED skipped_val⟩

end fraktory_domain.attractor.stage_status
