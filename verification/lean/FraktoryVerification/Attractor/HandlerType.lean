import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.Bytes
import FraktoryVerification.Attractor.Shape
open Aeneas Aeneas.Std Result

/-!
`BuiltInHandlerType::parse_bytes` / `BuiltInHandlerType::as_bytes`（Attractor 仕様の 9 種の組み込みハンドラ、
`models/attractor/types.qnt` の `BuiltInHandlerType`）および `HandlerType::classify_bytes`
（`models/attractor/types.qnt` の `HandlerType` の組み込み / 独自振り分け）が、
どの入力でも panic せず、仕様の綴り表と完全に一致し、ラウンドトリップ・単射性・全射性・
空入力拒否・組み込みと独自の排他的振り分けを満たすことを示す。
-/

namespace fraktory_domain.attractor.built_in_handler_type

open parse_built_in_handler_type_error

/-- 仕様（Attractor §2.8・§4.2）の正規バイト列。
Rust 側の定数を参照せず直接定義し、Rust 側の綴りが壊れたときに証明が落ちるようにする。 -/
def expectedBytes : BuiltInHandlerType → List Std.U8
  | .Start => [115#u8, 116#u8, 97#u8, 114#u8, 116#u8]
  | .Exit => [101#u8, 120#u8, 105#u8, 116#u8]
  | .Codergen => [99#u8, 111#u8, 100#u8, 101#u8, 114#u8, 103#u8, 101#u8, 110#u8]
  | .WaitHuman => [119#u8, 97#u8, 105#u8, 116#u8, 46#u8, 104#u8, 117#u8, 109#u8, 97#u8, 110#u8]
  | .Conditional => [99#u8, 111#u8, 110#u8, 100#u8, 105#u8, 116#u8, 105#u8, 111#u8, 110#u8, 97#u8, 108#u8]
  | .Parallel => [112#u8, 97#u8, 114#u8, 97#u8, 108#u8, 108#u8, 101#u8, 108#u8]
  | .ParallelFanIn => [112#u8, 97#u8, 114#u8, 97#u8, 108#u8, 108#u8, 101#u8, 108#u8, 46#u8, 102#u8, 97#u8, 110#u8, 95#u8, 105#u8, 110#u8]
  | .Tool => [116#u8, 111#u8, 111#u8, 108#u8]
  | .StackManagerLoop => [115#u8, 116#u8, 97#u8, 99#u8, 107#u8, 46#u8, 109#u8, 97#u8, 110#u8, 97#u8, 103#u8, 101#u8, 114#u8, 95#u8, 108#u8, 111#u8, 111#u8, 112#u8]

private theorem start_val : START.val = expectedBytes .Start := by
  simp [START, expectedBytes]

private theorem exit_val : EXIT.val = expectedBytes .Exit := by
  simp [EXIT, expectedBytes]

private theorem codergen_val : CODERGEN.val = expectedBytes .Codergen := by
  simp [CODERGEN, expectedBytes]

private theorem wait_human_val : WAIT_HUMAN.val = expectedBytes .WaitHuman := by
  simp [WAIT_HUMAN, expectedBytes]

private theorem conditional_val : CONDITIONAL.val = expectedBytes .Conditional := by
  simp [CONDITIONAL, expectedBytes]

private theorem parallel_val : PARALLEL.val = expectedBytes .Parallel := by
  simp [PARALLEL, expectedBytes]

private theorem parallel_fan_in_val : PARALLEL_FAN_IN.val = expectedBytes .ParallelFanIn := by
  simp [PARALLEL_FAN_IN, expectedBytes]

private theorem tool_val : TOOL.val = expectedBytes .Tool := by
  simp [TOOL, expectedBytes]

private theorem stack_manager_loop_val : STACK_MANAGER_LOOP.val = expectedBytes .StackManagerLoop := by
  simp [STACK_MANAGER_LOOP, expectedBytes]

theorem expectedBytes_injective {h₁ h₂ : BuiltInHandlerType}
    (h : expectedBytes h₁ = expectedBytes h₂) : h₁ = h₂ := by
  cases h₁ <;> cases h₂ <;> first | rfl | (simp [expectedBytes] at h)

theorem expectedBytes_ne_nil (h : BuiltInHandlerType) : expectedBytes h ≠ [] := by
  cases h <;> simp [expectedBytes]

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: 全 9 バリアントを場合分けし、`as_bytes` がそれぞれ対応する `expectedBytes` を
panic せずに返すことを示す。 -/
/-- `BuiltInHandlerType::as_bytes` は panic せず、仕様の正規バイト列を返す。 -/
@[step]
theorem BuiltInHandlerType.as_bytes_spec (h : BuiltInHandlerType) :
    BuiltInHandlerType.as_bytes h ⦃ b => b.val = expectedBytes h ⦄ := by
  cases h <;> simp [BuiltInHandlerType.as_bytes, start_val, exit_val, codergen_val, wait_human_val,
    conditional_val, parallel_val, parallel_fan_in_val, tool_val, stack_manager_loop_val]

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `as_bytes` の出力スライスが等しければその `.val` も等しく、`expectedBytes` の単射性から元のバリアントも一致する。 -/
/-- `BuiltInHandlerType::as_bytes` は単射である。 -/
theorem BuiltInHandlerType.as_bytes_injective (h₁ h₂ : BuiltInHandlerType)
    (heq : BuiltInHandlerType.as_bytes h₁ = BuiltInHandlerType.as_bytes h₂) : h₁ = h₂ := by
  cases h₁ <;> cases h₂ <;> first | rfl | (
    simp only [BuiltInHandlerType.as_bytes, ok.injEq] at heq
    have hval := congrArg Slice.val heq
    simp [START, EXIT, CODERGEN, WAIT_HUMAN, CONDITIONAL, PARALLEL, PARALLEL_FAN_IN, TOOL,
      STACK_MANAGER_LOOP] at hval)

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `parse_bytes` は先頭で空スライスなら `Err Empty` を返し、
そうでなければ 9 つの正規定数と `bytes::equal` で順に照合して一致したバリアントを `Ok` で返し、
いずれにも一致しなければ `Err UnlistedName` を返す。 -/
/-- `BuiltInHandlerType::parse_bytes` はどのバイト列でも panic せず、正規バイト列だけを受理し、
空入力は `Empty`、その他の入力は `UnlistedName` で拒否する。 -/
@[step]
theorem BuiltInHandlerType.parse_bytes_spec (bytes : Slice Std.U8) :
    BuiltInHandlerType.parse_bytes bytes ⦃ r =>
      match r with
      | .Ok h => bytes.val = expectedBytes h
      | .Err .Empty => bytes.val = []
      | .Err .UnlistedName => bytes.val ≠ [] ∧ ∀ h, bytes.val ≠ expectedBytes h ⦄ := by
  unfold BuiltInHandlerType.parse_bytes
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
      rw [hb1.mp h1, start_val]
    · rename_i h1
      step as ⟨ b2, hb2 ⟩
      split
      · rename_i h2
        simp only [WP.spec_ok]
        rw [hb2.mp h2, exit_val]
      · rename_i h2
        step as ⟨ b3, hb3 ⟩
        split
        · rename_i h3
          simp only [WP.spec_ok]
          rw [hb3.mp h3, codergen_val]
        · rename_i h3
          step as ⟨ b4, hb4 ⟩
          split
          · rename_i h4
            simp only [WP.spec_ok]
            rw [hb4.mp h4, wait_human_val]
          · rename_i h4
            step as ⟨ b5, hb5 ⟩
            split
            · rename_i h5
              simp only [WP.spec_ok]
              rw [hb5.mp h5, conditional_val]
            · rename_i h5
              step as ⟨ b6, hb6 ⟩
              split
              · rename_i h6
                simp only [WP.spec_ok]
                rw [hb6.mp h6, parallel_val]
              · rename_i h6
                step as ⟨ b7, hb7 ⟩
                split
                · rename_i h7
                  simp only [WP.spec_ok]
                  rw [hb7.mp h7, parallel_fan_in_val]
                · rename_i h7
                  step as ⟨ b8, hb8 ⟩
                  split
                  · rename_i h8
                    simp only [WP.spec_ok]
                    rw [hb8.mp h8, tool_val]
                  · rename_i h8
                    step as ⟨ b9, hb9 ⟩
                    split
                    · rename_i h9
                      simp only [WP.spec_ok]
                      rw [hb9.mp h9, stack_manager_loop_val]
                    · rename_i h9
                      simp only [WP.spec_ok]
                      refine ⟨hne, ?_⟩
                      intro h hh
                      cases h
                      · exact h1 (hb1.mpr (by rw [hh, start_val]))
                      · exact h2 (hb2.mpr (by rw [hh, exit_val]))
                      · exact h3 (hb3.mpr (by rw [hh, codergen_val]))
                      · exact h4 (hb4.mpr (by rw [hh, wait_human_val]))
                      · exact h5 (hb5.mpr (by rw [hh, conditional_val]))
                      · exact h6 (hb6.mpr (by rw [hh, parallel_val]))
                      · exact h7 (hb7.mpr (by rw [hh, parallel_fan_in_val]))
                      · exact h8 (hb8.mpr (by rw [hh, tool_val]))
                      · exact h9 (hb9.mpr (by rw [hh, stack_manager_loop_val]))

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `parse_bytes_spec` に単調性を適用し、`Ok h'` 以外の分岐が `expectedBytes h` の仮定に矛盾することから `h' = h` を導く。 -/
/-- 正規バイト列は panic せず対応する `BuiltInHandlerType` として必ず受理される。 -/
theorem BuiltInHandlerType.parse_bytes_accepts_known (h : BuiltInHandlerType) (bytes : Slice Std.U8)
    (heq : bytes.val = expectedBytes h) :
    BuiltInHandlerType.parse_bytes bytes ⦃ r => r = .Ok h ⦄ := by
  apply WP.spec_mono (BuiltInHandlerType.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok h' =>
    have hbytes : expectedBytes h = expectedBytes h' := by rw [← heq, hr]
    rw [expectedBytes_injective hbytes]
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil h (by rw [← heq, hr]))
    | UnlistedName => exact False.elim (hr.2 h heq)

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `parse_bytes_spec` を空スライスに適用すると、`Ok` と `UnlistedName` はどちらも `bytes.val ≠ []` を要求して矛盾するため `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseBuiltInHandlerTypeError.Empty` で拒否される。 -/
theorem BuiltInHandlerType.parse_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    BuiltInHandlerType.parse_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (BuiltInHandlerType.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok h' => exact False.elim (expectedBytes_ne_nil h' (by rw [← hr, h]))
  | Err err =>
    cases err with
    | Empty => rfl
    | UnlistedName => exact False.elim (hr.1 h)

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `parse_bytes_spec` を非空かつ表外のバイト列に適用すると、`Ok` と `Empty` が仮定に矛盾するため `Err UnlistedName` のみが残る。 -/
/-- 非空かつ正規表に無いバイト列は panic せず必ず `ParseBuiltInHandlerTypeError.UnlistedName` で拒否される。 -/
theorem BuiltInHandlerType.parse_bytes_rejects_unlisted (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ h, bytes.val ≠ expectedBytes h) :
    BuiltInHandlerType.parse_bytes bytes ⦃ r => r = .Err .UnlistedName ⦄ := by
  apply WP.spec_mono (BuiltInHandlerType.parse_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok h => exact False.elim (hunlisted h hr)
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | UnlistedName => rfl

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: `as_bytes_spec` で得た正規スライスに `parse_bytes_accepts_known` を適用してラウンドトリップを示す。 -/
/-- 全バリアントについて `parse_bytes (as_bytes h) = Ok h`（ラウンドトリップ）が panic せずに成り立つ。 -/
theorem BuiltInHandlerType.parse_bytes_roundtrip (h : BuiltInHandlerType) :
    (do let b ← BuiltInHandlerType.as_bytes h; BuiltInHandlerType.parse_bytes b) ⦃ r => r = .Ok h ⦄ := by
  step as ⟨ b, hb ⟩
  exact BuiltInHandlerType.parse_bytes_accepts_known h b hb

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: 同じ `h` へ受理される 2 つのスライスはどちらも `expectedBytes h` に等しい。 -/
/-- 単射性: 同じ `BuiltInHandlerType` を返す 2 つのバイト列は一致する。 -/
theorem BuiltInHandlerType.parse_bytes_injective (b₁ b₂ : Slice Std.U8) (h : BuiltInHandlerType)
    (h₁ : BuiltInHandlerType.parse_bytes b₁ = ok (.Ok h))
    (h₂ : BuiltInHandlerType.parse_bytes b₂ = ok (.Ok h)) :
    b₁.val = b₂.val := by
  have hs₁ := BuiltInHandlerType.parse_bytes_spec b₁
  have hs₂ := BuiltInHandlerType.parse_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-built-in-handler-type-names~2]
/-! 非形式の筋: 各バリアントに対応する正規バイト列定数を証人として構成し、`parse_bytes_accepts_known` で受理を示す。 -/
/-- 全射性: すべての `BuiltInHandlerType` に対して、それを返す正規バイト列が存在する。 -/
theorem BuiltInHandlerType.parse_bytes_surjective (h : BuiltInHandlerType) :
    ∃ b : Slice Std.U8, BuiltInHandlerType.parse_bytes b ⦃ r => r = .Ok h ⦄ := by
  cases h
  · exact ⟨START, BuiltInHandlerType.parse_bytes_accepts_known .Start START start_val⟩
  · exact ⟨EXIT, BuiltInHandlerType.parse_bytes_accepts_known .Exit EXIT exit_val⟩
  · exact ⟨CODERGEN, BuiltInHandlerType.parse_bytes_accepts_known .Codergen CODERGEN codergen_val⟩
  · exact ⟨WAIT_HUMAN, BuiltInHandlerType.parse_bytes_accepts_known .WaitHuman WAIT_HUMAN wait_human_val⟩
  · exact ⟨CONDITIONAL, BuiltInHandlerType.parse_bytes_accepts_known .Conditional CONDITIONAL conditional_val⟩
  · exact ⟨PARALLEL, BuiltInHandlerType.parse_bytes_accepts_known .Parallel PARALLEL parallel_val⟩
  · exact ⟨PARALLEL_FAN_IN, BuiltInHandlerType.parse_bytes_accepts_known .ParallelFanIn PARALLEL_FAN_IN parallel_fan_in_val⟩
  · exact ⟨TOOL, BuiltInHandlerType.parse_bytes_accepts_known .Tool TOOL tool_val⟩
  · exact ⟨STACK_MANAGER_LOOP, BuiltInHandlerType.parse_bytes_accepts_known .StackManagerLoop STACK_MANAGER_LOOP stack_manager_loop_val⟩

end fraktory_domain.attractor.built_in_handler_type

namespace fraktory_domain.attractor.handler_type

open built_in_handler_type
open parse_handler_type_error

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: `classify_bytes` は `BuiltInHandlerType::parse_bytes` の結果をそのまま振り分け、
`Ok h` を `Ok (some h)`、`Err Empty` を `Err Empty`、`Err UnlistedName` を `Ok none` に写す。 -/
/-- `HandlerType::classify_bytes` はどのバイト列でも panic せず、
組み込み名は `Ok (some h)`、それ以外の非空バイト列は `Ok none`（独自）、空入力は `Err Empty` を返す。 -/
@[step]
theorem HandlerType.classify_bytes_spec (bytes : Slice Std.U8) :
    HandlerType.classify_bytes bytes ⦃ r =>
      match r with
      | .Ok (some h) => bytes.val = expectedBytes h
      | .Ok none => bytes.val ≠ [] ∧ ∀ h, bytes.val ≠ expectedBytes h
      | .Err .Empty => bytes.val = [] ⦄ := by
  unfold HandlerType.classify_bytes
  step as ⟨ r, hr ⟩
  cases r with
  | Ok h =>
    simp only [WP.spec_ok]
    exact hr
  | Err err =>
    cases err with
    | Empty =>
      simp only [WP.spec_ok]
      exact hr
    | UnlistedName =>
      simp only [WP.spec_ok]
      exact hr

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: `classify_bytes_spec` に単調性を適用し、正規バイト列では `Ok (some h')` 以外の分岐が矛盾し、`expectedBytes_injective` から `h' = h` を得る。 -/
/-- 組み込みの正規バイト列は panic せず必ず `Ok (some h)` に振り分けられる。 -/
theorem HandlerType.classify_bytes_accepts_built_in (h : BuiltInHandlerType) (bytes : Slice Std.U8)
    (heq : bytes.val = expectedBytes h) :
    HandlerType.classify_bytes bytes ⦃ r => r = .Ok (some h) ⦄ := by
  apply WP.spec_mono (HandlerType.classify_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok opt =>
    cases opt with
    | some h' =>
      have hbytes : expectedBytes h = expectedBytes h' := by rw [← heq, hr]
      rw [expectedBytes_injective hbytes]
    | none =>
      exact False.elim (hr.2 h heq)
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil h (by rw [← heq, hr]))

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: `classify_bytes_spec` を非空かつ組み込み表外のバイト列に適用すると、`Ok (some _)` と `Err Empty` が矛盾し `Ok none` のみが残る。 -/
/-- 非空かつ組み込み表に無いバイト列は panic せず必ず `Ok none`（独自）に振り分けられる。 -/
theorem HandlerType.classify_bytes_accepts_custom (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ h, bytes.val ≠ expectedBytes h) :
    HandlerType.classify_bytes bytes ⦃ r => r = .Ok none ⦄ := by
  apply WP.spec_mono (HandlerType.classify_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok opt =>
    cases opt with
    | some h => exact False.elim (hunlisted h hr)
    | none => rfl
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: `classify_bytes_spec` を空スライスに適用すると、`Ok (some _)` と `Ok none` が矛盾し `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseHandlerTypeError.Empty` で拒否される。 -/
theorem HandlerType.classify_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    HandlerType.classify_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (HandlerType.classify_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok opt =>
    cases opt with
    | some h' => exact False.elim (expectedBytes_ne_nil h' (by rw [← hr, h]))
    | none => exact False.elim (hr.1 h)
  | Err err =>
    cases err with
    | Empty => rfl

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: `BuiltInHandlerType.as_bytes_spec` で得た正規スライスに `classify_bytes_accepts_built_in` を適用する。 -/
/-- 全 9 種の組み込みハンドラについて `classify_bytes (as_bytes h) = Ok (some h)`（ラウンドトリップ）が成り立つ。 -/
theorem HandlerType.classify_bytes_roundtrip_built_in (h : BuiltInHandlerType) :
    (do let b ← BuiltInHandlerType.as_bytes h; HandlerType.classify_bytes b) ⦃ r => r = .Ok (some h) ⦄ := by
  step as ⟨ b, hb ⟩
  exact HandlerType.classify_bytes_accepts_built_in h b hb

-- [lean->req~attractor-handler-type-classification~2]
/-! 非形式の筋: 同じ `some h` を返す 2 つのスライスはどちらも `expectedBytes h` に等しい。 -/
/-- 単射性: 同じ組み込みハンドラへ振り分けられる 2 つのバイト列は一致する。 -/
theorem HandlerType.classify_bytes_built_in_injective (b₁ b₂ : Slice Std.U8) (h : BuiltInHandlerType)
    (h₁ : HandlerType.classify_bytes b₁ = ok (.Ok (some h)))
    (h₂ : HandlerType.classify_bytes b₂ = ok (.Ok (some h))) :
    b₁.val = b₂.val := by
  have hs₁ := HandlerType.classify_bytes_spec b₁
  have hs₂ := HandlerType.classify_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes` は最初に `classify_bytes type_bytes` を呼び、
`Ok opt` なら `shape` を見ずに `opt`（組み込みなら `some h`、独自なら `none`）をそのまま返し、
`Err Empty`（空入力）のときだけ `Shape.handler_type shape` の結果を `some` で包んで返す。 -/
/-- `HandlerType::resolve_bytes` はどの入力でも panic せず、非空の `type_bytes` が組み込み名なら `some h`、
表外の非空名なら `none`（独自）、空なら `shape` 由来の組み込みハンドラ `some (expectedHandlerType shape)` を返す。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
@[step]
theorem HandlerType.resolve_bytes_spec (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r =>
      match r with
      | some h =>
          (type_bytes.val = expectedBytes h) ∨
            (type_bytes.val = [] ∧ h = expectedHandlerType shape)
      | none =>
          type_bytes.val ≠ [] ∧ ∀ h, type_bytes.val ≠ expectedBytes h ⦄ := by
  unfold HandlerType.resolve_bytes
  step as ⟨ r, hr ⟩
  cases r with
  | Ok opt =>
    cases opt with
    | some h =>
      simp only [WP.spec_ok]
      exact Or.inl hr
    | none =>
      simp only [WP.spec_ok]
      exact hr
  | Err err =>
    cases err with
    | Empty =>
      step as ⟨ h, hh ⟩
      exact Or.inr ⟨hr, hh⟩

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes_spec` を空スライスに適用すると、組み込み正規バイト列は非空なので
`expectedBytes h = []` と `none` の分岐が矛盾し、`some (expectedHandlerType shape)` のみが残る。 -/
/-- `type` が空のとき、`HandlerType::resolve_bytes` は panic せず `shape` 由来の組み込みハンドラへフォールバックする。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
theorem HandlerType.resolve_bytes_empty_falls_back_to_shape
    (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape) (hempty : type_bytes.val = []) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r => r = some (expectedHandlerType shape) ⦄ := by
  apply WP.spec_mono (HandlerType.resolve_bytes_spec type_bytes shape)
  intro r hr
  cases r with
  | some h =>
    rcases hr with hbuilt | ⟨-, hshape⟩
    · exact False.elim (expectedBytes_ne_nil h (by rw [← hbuilt, hempty]))
    · rw [hshape]
  | none =>
    exact False.elim (hr.1 hempty)

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes_spec` を組み込み正規バイト列に適用すると、空の分岐と `none` の分岐が矛盾し、
`expectedBytes_injective` から `shape` によらず `some h` を得る。 -/
/-- `type` が組み込みハンドラ名のとき、`HandlerType::resolve_bytes` は `shape` によらずその組み込みハンドラを優先する。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
theorem HandlerType.resolve_bytes_built_in_overrides_shape
    (h : BuiltInHandlerType) (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape)
    (heq : type_bytes.val = expectedBytes h) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r => r = some h ⦄ := by
  apply WP.spec_mono (HandlerType.resolve_bytes_spec type_bytes shape)
  intro r hr
  cases r with
  | some h' =>
    rcases hr with hbuilt | ⟨hempty, -⟩
    · have hbytes : expectedBytes h = expectedBytes h' := by rw [← heq, hbuilt]
      rw [expectedBytes_injective hbytes]
    · exact False.elim (expectedBytes_ne_nil h (by rw [← heq, hempty]))
  | none =>
    exact False.elim (hr.2 h heq)

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes_spec` を非空かつ組み込み表外のバイト列に適用すると、`some _` の両分岐が矛盾し、
`shape` によらず `none`（独自ハンドラ）のみが残る。 -/
/-- `type` が非空の独自ハンドラ名のとき、`HandlerType::resolve_bytes` は `shape` によらず独自ハンドラ（`none`）を優先する。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
theorem HandlerType.resolve_bytes_custom_overrides_shape
    (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape)
    (hne : type_bytes.val ≠ []) (hunlisted : ∀ h, type_bytes.val ≠ expectedBytes h) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r => r = none ⦄ := by
  apply WP.spec_mono (HandlerType.resolve_bytes_spec type_bytes shape)
  intro r hr
  cases r with
  | some h =>
    rcases hr with hbuilt | ⟨hempty, -⟩
    · exact False.elim (hunlisted h hbuilt)
    · exact False.elim (hne hempty)
  | none => rfl

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes_spec` に単調性を適用し、`r` を `some h` と `none` で場合分けして双方向 `↔` を示す。 -/
/-- 双方向性: `HandlerType::resolve_bytes` は panic せず、独自ハンドラ（`none`）を返すことと、
`type_bytes` が非空かつ組み込み 9 種に一致しないことは、`shape` によらず同値である。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
theorem HandlerType.resolve_bytes_none_iff_custom
    (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r =>
      r = none ↔ (type_bytes.val ≠ [] ∧ ∀ h, type_bytes.val ≠ expectedBytes h) ⦄ := by
  apply WP.spec_mono (HandlerType.resolve_bytes_spec type_bytes shape)
  intro r hr
  cases r with
  | some h =>
    constructor
    · intro hcontr
      cases hcontr
    · rintro ⟨hne, hunlisted⟩
      rcases hr with hbuilt | ⟨hempty, -⟩
      · exact False.elim (hunlisted h hbuilt)
      · exact False.elim (hne hempty)
  | none =>
    constructor
    · intro _
      exact hr
    · intro _
      rfl

-- [lean->req~attractor-dot-type-overrides-shape~1]
/-! 非形式の筋: `resolve_bytes_empty_falls_back_to_shape` で得た `expectedHandlerType shape` を
`toQuintHandlerType` で写し、全 9 種の `Shape` を場合分けして Quint の `resolveNodeHandlerName ""` と一致することを示す。 -/
/-- `type` が空のとき、`HandlerType::resolve_bytes` の結果は Quint 仕様（`ValueRules.lean` の `resolveNodeHandlerName ""`）と一致する。
Quint: models/attractor/value_rules.qnt :: nodeTypeOverridesShape -/
theorem HandlerType.resolve_bytes_empty_matches_quint
    (type_bytes : Slice Std.U8) (shape : attractor.shape.Shape) (hempty : type_bytes.val = []) :
    HandlerType.resolve_bytes type_bytes shape ⦃ r =>
      ∃ h, r = some h ∧
        Quint.ValueRules.Gen.builtInHandlerName (toQuintHandlerType h) =
          Quint.ValueRules.Gen.resolveNodeHandlerName "" (toQuintShape shape) ⦄ := by
  apply WP.spec_mono (HandlerType.resolve_bytes_empty_falls_back_to_shape type_bytes shape hempty)
  intro r hr
  refine ⟨expectedHandlerType shape, hr, ?_⟩
  cases shape <;>
    simp only [expectedHandlerType, toQuintHandlerType, toQuintShape,
      Quint.ValueRules.Gen.resolveNodeHandlerName, Quint.ValueRules.Gen.handlerTypeOfShape,
      Quint.ValueRules.Gen.builtInHandlerName, ne_eq, not_true_eq_false, ↓reduceIte]

end fraktory_domain.attractor.handler_type
