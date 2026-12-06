import FraktoryVerification.Generated.FraktoryDomain
open Aeneas Aeneas.Std Result

/-!
NodeId の識別子の検査（`check_identifier`）が、どのバイト列でも panic せず、
`Ok` を返すことと、バイト列が `[A-Za-z_][A-Za-z0-9_]*` に合うことが同値であることを示す。
`NodeId::parse` は、中で呼ぶ `str::as_bytes` と `String` の `From<&str>` が Aeneas で axiom になるので、
その振る舞いを前提にした形で示す（axiom に仕様を与えると何でも示せてしまうため）。
-/

namespace fraktory_domain

open attractor.node_id attractor.parse_node_id_error

/-- 識別子の先頭に置けるバイト（`A`〜`Z`、`a`〜`z`、`_`）。Rust の関数を参照せず、ここに直接書く。 -/
def IsStart (b : Std.U8) : Prop :=
  (65 ≤ b.val ∧ b.val ≤ 90) ∨ (97 ≤ b.val ∧ b.val ≤ 122) ∨ b.val = 95

/-- 識別子の2文字目以降に置けるバイト（先頭に置けるものと `0`〜`9`）。 -/
def IsContinue (b : Std.U8) : Prop := IsStart b ∨ (48 ≤ b.val ∧ b.val ≤ 57)

/-- バイト列が `[A-Za-z_][A-Za-z0-9_]*` に合う。 -/
def IsIdentifier (l : List Std.U8) : Prop :=
  ∃ h : 0 < l.length, IsStart l[0] ∧ ∀ (i : Nat) (hi : i < l.length), 0 < i → IsContinue l[i]

/-- `is_identifier_start` は panic せず、先頭に置けるバイトのときだけ `true` を返す。 -/
@[step]
theorem is_identifier_start_spec (b : Std.U8) :
    is_identifier_start b ⦃ r => r = true ↔ IsStart b ⦄ := by
  have h95 : (95#uscalar : Std.U8).val = 95 := rfl
  unfold is_identifier_start IsStart
  split_ifs <;> (try split) <;> simp_all

/-- `is_identifier_continue` は panic せず、2文字目以降に置けるバイトのときだけ `true` を返す。 -/
@[step]
theorem is_identifier_continue_spec (b : Std.U8) :
    is_identifier_continue b ⦃ r => r = true ↔ IsContinue b ⦄ := by
  have h95 : (95#uscalar : Std.U8).val = 95 := rfl
  unfold is_identifier_continue IsContinue IsStart
  split_ifs <;> (try split) <;> simp_all

/-- 2文字目以降を見るループは panic しない。`index` より前（先頭を除く）がすべて規則に合うなら、
`Ok` を返すことと、先頭を除くすべてのバイトが規則に合うことは同値。 -/
theorem check_identifier_loop_spec (bytes : Slice Std.U8) (index : Std.Usize)
    (h1 : 1 ≤ index.val) (h2 : index.val ≤ bytes.length)
    (hpre : ∀ (j : Nat) (hj : j < bytes.length), 0 < j → j < index.val → IsContinue bytes.val[j]) :
    check_identifier_loop bytes index ⦃ r =>
      (r = .Ok () ↔ ∀ (j : Nat) (hj : j < bytes.length), 0 < j → IsContinue bytes.val[j]) ⦄ := by
  unfold check_identifier_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => bytes.length - i.val)
    (fun i => 1 ≤ i.val ∧ i.val ≤ bytes.length ∧
      ∀ (j : Nat) (hj : j < bytes.length), 0 < j → j < i.val → IsContinue bytes.val[j])
  · rintro i ⟨hi1, hi2, hipre⟩
    unfold check_identifier_loop.body
    dsimp only
    split
    · step as ⟨ b, hb ⟩
      step as ⟨ c, hc ⟩
      split
      · step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hj0 hji
        by_cases hlt : j < i.val
        · exact hipre j hj hj0 hlt
        · have hj_eq : j = i.val := by scalar_tac
          subst hj_eq
          simp_all
      · simp only [WP.spec_ok, reduceCtorEq, false_iff, not_forall]
        refine ⟨i.val, by scalar_tac, by omega, ?_⟩
        simp_all
    · simp only [WP.spec_ok, true_iff]
      intro j hj hj0
      exact hipre j hj hj0 (by scalar_tac)
  · exact ⟨h1, h2, hpre⟩

-- [lean->req~attractor-node-id~1]
/-- `check_identifier` はどのバイト列でも panic しない。`Ok` なら必ず規則を満たし、規則を満たすなら必ず `Ok`。 -/
theorem check_identifier_spec (bytes : Slice Std.U8) :
    check_identifier bytes ⦃ r => (r = .Ok () ↔ IsIdentifier bytes.val) ⦄ := by
  unfold check_identifier
  step as ⟨ e, he ⟩
  split
  · simp only [WP.spec_ok, reduceCtorEq, false_iff, IsIdentifier]
    simp_all
  · have hlen : 0 < bytes.length := by
      simp_all [List.length_pos_iff]
    step as ⟨ b, hb ⟩
    step as ⟨ s, hs ⟩
    split
    · apply WP.spec_mono (check_identifier_loop_spec bytes 1#usize (by simp) (by scalar_tac)
        (by intro j _ h0 h1; simp at h1; omega))
      intro r hr
      rw [hr]
      unfold IsIdentifier
      constructor
      · intro hall
        exact ⟨hlen, by simp_all, hall⟩
      · rintro ⟨_, _, hall⟩
        exact hall
    · simp only [WP.spec_ok, reduceCtorEq, false_iff, IsIdentifier]
      rintro ⟨_, hstart, _⟩
      simp_all

-- [lean->req~attractor-node-id~1]
/-- `as_bytes` が `b` を返し、`String` の `from` が panic しないなら、`parse` は panic せず、
`Ok` なら `b` は規則を満たし、`Err` なら `b` は規則を満たさない（規則を満たす入力は必ず `Ok`）。 -/
theorem NodeId.parse_spec (text : Str) (b : Slice Std.U8) (hb : core.str.Str.as_bytes text = ok b)
    (hfrom : alloc.string.String.Insts.CoreConvertFromShared0Str.from text ⦃ _ => True ⦄) :
    NodeId.parse text ⦃ r =>
      match r with
      | .Ok _ => IsIdentifier b.val
      | .Err _ => ¬ IsIdentifier b.val ⦄ := by
  unfold NodeId.parse
  rw [hb]
  simp only [bind_ok]
  apply WP.spec_bind (check_identifier_spec b)
  intro r hr
  cases r with
  | Ok u =>
    simp only
    apply WP.spec_bind hfrom
    intro s _
    simp only [WP.spec_ok]
    exact hr.mp rfl
  | Err e =>
    simp only [WP.spec_ok]
    intro hid
    cases hr.mpr hid

/-- `check_identifier` が返したエラーを、`parse` はそのまま返す。 -/
theorem NodeId.parse_err (text : Str) (b : Slice Std.U8) (hb : core.str.Str.as_bytes text = ok b)
    (e : ParseNodeIdError) (he : check_identifier b = ok (.Err e)) :
    NodeId.parse text = ok (.Err e) := by
  unfold NodeId.parse
  rw [hb]
  simp only [bind_ok, he]

end fraktory_domain
