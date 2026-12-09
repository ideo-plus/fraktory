import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Attractor.HandlerType
open Aeneas Aeneas.Std Result

/-!
`CustomHandlerType::check_bytes`（Attractor §4.12 および `attractor-vo-design` の独自ハンドラ名規則）が、
どのバイト列でも panic せず、空入力は `Empty`、組み込み 9 種の正規バイト列は対応する `BuiltInName h` で拒否し、
それ以外の非空バイト列（空白のみの文字列を含む）は必ず `Ok ()` で受理すること、
および `HandlerType::classify_bytes` との排他的整合性を満たすことを示す。
-/

namespace fraktory_domain.attractor.custom_handler_type

open built_in_handler_type
open handler_type
open parse_custom_handler_type_error

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes` は `BuiltInHandlerType::parse_bytes` の結果をそのまま振り分け、
`Ok h` を `Err (BuiltInName h)`、`Err Empty` を `Err Empty`、`Err UnlistedName` を `Ok ()` に写す。 -/
/-- `CustomHandlerType::check_bytes` はどのバイト列でも panic せず、
非空かつ組み込み表外のバイト列だけを受理し、空入力は `Empty`、組み込み名は対応する `BuiltInName h` で拒否する。 -/
@[step]
theorem CustomHandlerType.check_bytes_spec (bytes : Slice Std.U8) :
    CustomHandlerType.check_bytes bytes ⦃ r =>
      match r with
      | .Ok () => bytes.val ≠ [] ∧ ∀ h, bytes.val ≠ expectedBytes h
      | .Err .Empty => bytes.val = []
      | .Err (.BuiltInName h) => bytes.val = expectedBytes h ⦄ := by
  unfold CustomHandlerType.check_bytes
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

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes_spec` を非空かつ組み込み表外のバイト列に適用すると、
`Err Empty` と `Err (BuiltInName _)` が仮定に矛盾し `Ok ()` のみが残る。 -/
/-- 非空かつ組み込み表に無いバイト列は panic せず必ず `Ok ()` で受理される。 -/
theorem CustomHandlerType.check_bytes_accepts_custom (bytes : Slice Std.U8)
    (hne : bytes.val ≠ []) (hunlisted : ∀ h, bytes.val ≠ expectedBytes h) :
    CustomHandlerType.check_bytes bytes ⦃ r => r = .Ok () ⦄ := by
  apply WP.spec_mono (CustomHandlerType.check_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok u =>
    cases u
    rfl
  | Err err =>
    cases err with
    | Empty => exact False.elim (hne hr)
    | BuiltInName h => exact False.elim (hunlisted h hr)

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes_spec` を空スライスに適用すると、
`Ok ()` と `Err (BuiltInName _)` はどちらも非空を要求して矛盾するため `Err Empty` のみが残る。 -/
/-- 空バイト列は panic せず必ず `ParseCustomHandlerTypeError.Empty` で拒否される。 -/
theorem CustomHandlerType.check_bytes_rejects_empty (bytes : Slice Std.U8) (h : bytes.val = []) :
    CustomHandlerType.check_bytes bytes ⦃ r => r = .Err .Empty ⦄ := by
  apply WP.spec_mono (CustomHandlerType.check_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ => exact False.elim (hr.1 h)
  | Err err =>
    cases err with
    | Empty => rfl
    | BuiltInName h' => exact False.elim (expectedBytes_ne_nil h' (by rw [← hr, h]))

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes_spec` を組み込み正規バイト列に適用すると、
`Ok ()` と `Err Empty` が矛盾し、`expectedBytes_injective` から重なった `BuiltInName h` が一意に定まる。 -/
/-- 組み込みの正規バイト列は panic せず必ず対応する `ParseCustomHandlerTypeError.BuiltInName h` で拒否される。 -/
theorem CustomHandlerType.check_bytes_rejects_built_in (h : BuiltInHandlerType) (bytes : Slice Std.U8)
    (heq : bytes.val = expectedBytes h) :
    CustomHandlerType.check_bytes bytes ⦃ r => r = .Err (.BuiltInName h) ⦄ := by
  apply WP.spec_mono (CustomHandlerType.check_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok _ => exact False.elim (hr.2 h heq)
  | Err err =>
    cases err with
    | Empty => exact False.elim (expectedBytes_ne_nil h (by rw [← heq, hr]))
    | BuiltInName h' =>
      have hbytes : expectedBytes h = expectedBytes h' := by rw [← heq, hr]
      rw [expectedBytes_injective hbytes]

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `BuiltInHandlerType.as_bytes_spec` で得た正規スライスに `check_bytes_rejects_built_in` を適用する。 -/
/-- 全 9 種の組み込みハンドラについて `check_bytes (as_bytes h) = Err (BuiltInName h)` が成り立つ。 -/
theorem CustomHandlerType.check_bytes_rejects_built_in_as_bytes (h : BuiltInHandlerType) :
    (do let b ← BuiltInHandlerType.as_bytes h; CustomHandlerType.check_bytes b)
      ⦃ r => r = .Err (.BuiltInName h) ⦄ := by
  step as ⟨ b, hb ⟩
  exact CustomHandlerType.check_bytes_rejects_built_in h b hb

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes_spec` の各分岐から、`Ok ()` を返すことと非空かつ組み込み表外であることの同値性を示す。 -/
/-- `check_bytes` が `Ok ()` を返すことと、バイト列が非空かつ組み込み表外であることは同値である。 -/
theorem CustomHandlerType.check_bytes_iff_custom (bytes : Slice Std.U8) :
    CustomHandlerType.check_bytes bytes ⦃ r =>
      (r = .Ok () ↔ bytes.val ≠ [] ∧ ∀ h, bytes.val ≠ expectedBytes h) ⦄ := by
  apply WP.spec_mono (CustomHandlerType.check_bytes_spec bytes)
  intro r hr
  cases r with
  | Ok u =>
    cases u
    constructor
    · intro _
      exact hr
    · intro _
      rfl
  | Err err =>
    cases err with
    | Empty =>
      constructor
      · intro hcontr
        cases hcontr
      · intro hcust
        exact False.elim (hcust.1 hr)
    | BuiltInName h =>
      constructor
      · intro hcontr
        cases hcontr
      · intro hcust
        exact False.elim (hcust.2 h hr)

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: 同じ `BuiltInName h` で拒否される 2 つのスライスはどちらも `expectedBytes h` に等しい。 -/
/-- 単射性: 同じ組み込みハンドラ名として拒否される 2 つのバイト列は一致する。 -/
theorem CustomHandlerType.check_bytes_built_in_injective (b₁ b₂ : Slice Std.U8) (h : BuiltInHandlerType)
    (h₁ : CustomHandlerType.check_bytes b₁ = ok (.Err (.BuiltInName h)))
    (h₂ : CustomHandlerType.check_bytes b₂ = ok (.Err (.BuiltInName h))) :
    b₁.val = b₂.val := by
  have hs₁ := CustomHandlerType.check_bytes_spec b₁
  have hs₂ := CustomHandlerType.check_bytes_spec b₂
  rw [h₁, WP.spec_ok] at hs₁
  rw [h₂, WP.spec_ok] at hs₂
  rw [hs₁, hs₂]

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: `check_bytes_spec` と `HandlerType.classify_bytes_spec` を同一入力へ適用し、
9 通りの組み合わせのうち整合する 3 通り以外が非空性・表外条件・`expectedBytes_injective` で矛盾することを示す。 -/
/-- `CustomHandlerType::check_bytes` と `HandlerType::classify_bytes` はすべての入力について排他的に整合する。 -/
theorem CustomHandlerType.check_bytes_matches_classify_bytes (bytes : Slice Std.U8) :
    (do
      let c ← CustomHandlerType.check_bytes bytes
      let k ← HandlerType.classify_bytes bytes
      ok (c, k)) ⦃ p =>
        match p with
        | (.Ok (), .Ok none) => True
        | (.Err .Empty, .Err .Empty) => True
        | (.Err (.BuiltInName h₁), .Ok (some h₂)) => h₁ = h₂
        | _ => False ⦄ := by
  step as ⟨ c, hc ⟩
  step as ⟨ k, hk ⟩
  cases c with
  | Ok u =>
    cases u
    cases k with
    | Ok opt =>
      cases opt with
      | some h => exact False.elim (hc.2 h hk)
      | none => trivial
    | Err err =>
      cases err with
      | Empty => exact False.elim (hc.1 hk)
  | Err ce =>
    cases ce with
    | Empty =>
      cases k with
      | Ok opt =>
        cases opt with
        | some h => exact False.elim (expectedBytes_ne_nil h (by rw [← hk, hc]))
        | none => exact False.elim (hk.1 hc)
      | Err ke =>
        cases ke with
        | Empty => trivial
    | BuiltInName h₁ =>
      cases k with
      | Ok opt =>
        cases opt with
        | some h₂ =>
          have hbytes : expectedBytes h₁ = expectedBytes h₂ := by rw [← hc, hk]
          exact expectedBytes_injective hbytes
        | none => exact False.elim (hk.2 h₁ hc)
      | Err ke =>
        cases ke with
        | Empty => exact False.elim (expectedBytes_ne_nil h₁ (by rw [← hc, hk]))

-- [lean->req~attractor-custom-handler-type~2]
/-! 非形式の筋: 組み込み 9 種の正規バイト列はいずれも ASCII 小文字で始まるため、
先頭バイトが空白（0x20）・タブ（0x09）・改行（0x0A）の非空バイト列はどの組み込み名とも一致せず、必ず `Ok ()` で受理される。 -/
/-- 先頭バイトが ASCII 空白（` ` / `\t` / `\n`）である非空バイト列（空白のみの文字列を含む）は必ず `Ok ()` で受理される。 -/
theorem CustomHandlerType.check_bytes_accepts_ascii_whitespace_leading (bytes : Slice Std.U8)
    (b : Std.U8) (rest : List Std.U8)
    (hcons : bytes.val = b :: rest)
    (hws : b = 32#u8 ∨ b = 9#u8 ∨ b = 10#u8) :
    CustomHandlerType.check_bytes bytes ⦃ r => r = .Ok () ⦄ := by
  apply CustomHandlerType.check_bytes_accepts_custom bytes
  · rw [hcons]
    intro hnil
    cases hnil
  · intro h heq
    rw [hcons] at heq
    rcases hws with rfl | rfl | rfl <;> cases h <;> simp [expectedBytes] at heq

end fraktory_domain.attractor.custom_handler_type
