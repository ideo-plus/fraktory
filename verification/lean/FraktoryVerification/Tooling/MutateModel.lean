import FraktoryVerification.Generated.FraktoryToolDecision
import FraktoryVerification.Tooling.Gate
open Aeneas Aeneas.Std Result

/-!
`.qnt` の変異検査（`cargo xtask mutate-model` と `cargo xtask mutate-model-changes` の
`fraktory_tool_decision::mutate_model`）の判断の証明。

翻訳元の Quint のモデルは `models/tooling/mutate_model.qnt` で、定理の名前はその不変条件の名前に合わせる。各定理の
`Quint:` の行が、対応する不変条件を指す。

| Quint の不変条件 | 定理 |
| --- | --- |
| `rejectedNeedsSameInvariants` | `rejectedNeedsSameInvariants` |
| `rejectedNeedsMbtMismatch` | `rejectedNeedsMbtMismatch` |
| `matchingMutantIsRejected` | `matchingMutantIsRejected` |
| `controlsAreNotRejected` | `controlsAreNotRejected`、`selfCheckCatchesAnyFailureJudge` |
| `noBaseRuns` | `noBaseRuns` |
| `skipNeedsNoRelevantChange` | `skipNeedsNoRelevantChange` |
| `otherEventsAlwaysRun`、`unchangedPullRequestSkips` | 証明しない（イベントの名前のバイトの中身を見るので、MBT と proptest で確かめる） |
| `replacementHitsExactlyOnce` | 証明しない（`Occurrence::of` の数え方は MBT と proptest で確かめる。ここでは panic しないことだけ） |

Quint には panic が無いので、「どの入力でも panic しない」は Lean だけで示す（`*_no_panic` と各 `*_spec`）。
cargo test の出力を読む `MismatchAt::read` も、panic しないことだけをここで示す。読み方が `mutate-model.mjs` の
正規表現と同じであることは、`crates/fraktory-tool-decision/tests/mutate_model_oracles.rs` が node で確かめる。

拒否できたと数える条件（`Rejects`）は、Rust の関数を参照せずに、`mutate_model.qnt` の `rejectedBy` を写してここに
直接書く。Rust の側を壊すと証明が落ちるようにするためである。
-/

namespace fraktory_tool_decision.MutateModel

open mutate_model.judge mutate_model.verdict mutate_model.mbt mutate_model.mbt_verdict mutate_model.mismatch
open mutate_model.expectation

/-- 宣言どおりに食い違った MBT。 -/
def Declared (e : Expectation) : Mbt := .Diverged { action := some e.action, item := some e.item }

/-- `mutate_model.qnt` の `rejectedBy`。不変条件ごとの違反の回数が宣言と一致し、MBT が宣言した action と項目で
最初に食い違った。 -/
def Rejects (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation) : Prop :=
  violated.val = declared.val ∧ mbt = Declared e

/-- 判定から「拒否できたか」までを1つにした関数。xtask は `judge` の結果に `rejected` を呼ぶ。 -/
def rejectedBy (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation) : Result Bool := do
  let v ← judge violated declared mbt e
  Verdict.rejected v

theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

/-! ### 違反の回数の比べ方

非形式の筋: `same_counts` は長さが違えば `false`、同じなら添字の小さい方から1つずつ比べ、違えば `false`、最後まで
同じなら `true` を返す。ループの不変条件は「`index` より前が等しい」。違う要素を見つけたなら、その添字で2つの
列は違う。最後まで進んだなら、前置きが列全体なので2つの列は等しい。 -/

theorem same_counts_loop_spec (left right : Slice Std.U32) (index : Std.Usize) (hlen : left.length = right.length)
    (h : index.val ≤ left.length) (hpre : left.val.take index.val = right.val.take index.val) :
    same_counts_loop left right index ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold same_counts_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => left.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ left.length ∧ left.val.take i.val = right.val.take i.val)
  · rintro i ⟨hi, hipre⟩
    unfold same_counts_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      step as ⟨ y, hy ⟩
      split
      · rename_i hxy
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hlr
        have heq : x = y := by simp only [hx, hy, hlr]
        simp [heq] at hxy
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi' ⟩
        have hti : left.val.take i'.val = right.val.take i'.val := by
          rw [hi', take_succ_of_lt _ _ (by scalar_tac), take_succ_of_lt _ _ (by scalar_tac), hipre, ← hx, ← hy, hxy']
        refine ⟨by scalar_tac, hti, by scalar_tac⟩
    · rename_i hge
      have hil : i.val = left.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      have e := hipre
      rw [hil, List.take_of_length_le (le_of_eq rfl), hlen, List.take_of_length_le (le_of_eq rfl)] at e
      exact e
  · exact ⟨h, hpre⟩

/-- `same_counts` は panic せず、2つの列が等しいときだけ `true` を返す。 -/
@[step]
theorem same_counts_spec (left right : Slice Std.U32) :
    same_counts left right ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold same_counts
  dsimp only
  split
  · rename_i hne
    simp only [WP.spec_ok, reduceCtorEq, false_iff]
    intro heq
    have hlen : left.len = right.len := by simp [Slice.len, heq]
    simp [hlen] at hne
  · rename_i heq
    simp only [bne_iff_ne, ne_eq, not_not] at heq
    have hlen : left.length = right.length := by simpa using congrArg UScalar.val heq
    exact same_counts_loop_spec left right 0#usize hlen (by simp) (by simp)

/-- `names` は、観測した名前が宣言の名前と同じときだけ `true` を返す。 -/
@[step]
theorem names_spec (observed : Option Std.Usize) (declared : Std.Usize) :
    names observed declared ⦃ r => r = true ↔ observed = some declared ⦄ := by
  unfold names
  cases observed <;> simp

/-- `mbt_verdict` は、MBT が宣言どおりに食い違ったときだけ `Matched` を返す。 -/
@[step]
theorem mbt_verdict_spec (mbt : Mbt) (e : Expectation) :
    mbt_verdict mbt e ⦃ v => v = .Matched ↔ mbt = Declared e ⦄ := by
  unfold mbt_verdict
  cases mbt with
  | Passed => simp [Declared]
  | Unreadable => simp [Declared]
  | Diverged m =>
    obtain ⟨a, i⟩ := m
    step*
    · simp [Declared, *]
    · simp [Declared, *]
    · simp [Declared, *]

/-- `judge` は panic せず、違反の回数が一致することと、MBT が宣言どおりに食い違ったことを、それぞれ報告する。 -/
@[step]
theorem judge_spec (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation) :
    judge violated declared mbt e ⦃ v =>
      (v.invariants_match = true ↔ violated.val = declared.val) ∧ (v.mbt = .Matched ↔ mbt = Declared e) ⦄ := by
  unfold judge
  step*

/-- `rejected` は、2つの部分がどちらも一致したときだけ `true` を返す。 -/
@[step]
theorem rejected_spec (v : Verdict) :
    Verdict.rejected v ⦃ r => r = true ↔ v.invariants_match = true ∧ v.mbt = .Matched ⦄ := by
  unfold Verdict.rejected
  obtain ⟨b, m⟩ := v
  cases b <;> cases m <;> simp

/-- 拒否できたと判定するのは、`Rejects` が成り立つときだけで、成り立つときは必ずそう判定する。 -/
theorem rejectedBy_spec (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation) :
    rejectedBy violated declared mbt e ⦃ r => r = true ↔ Rejects violated declared mbt e ⦄ := by
  unfold rejectedBy Rejects
  step*

/-- `judge` はどの入力でも panic しない。 -/
theorem judge_no_panic (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation) :
    judge violated declared mbt e ⦃ _ => True ⦄ :=
  WP.spec_mono (judge_spec violated declared mbt e) (fun _ _ => trivial)

/-- 違反した不変条件の集合が宣言と一致しなければ、拒否できたと数えない。

Quint: `models/tooling/mutate_model.qnt` の `rejectedNeedsSameInvariants` -/
theorem rejectedNeedsSameInvariants (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation)
    (h : violated.val ≠ declared.val) : rejectedBy violated declared mbt e ⦃ r => r = false ⦄ := by
  apply WP.spec_mono (rejectedBy_spec violated declared mbt e)
  intro r hr
  cases r
  · rfl
  · exact absurd (hr.mp rfl).1 h

/-- MBT が通ったか、食い違いを読めないか、宣言と違う action か項目で食い違ったなら、拒否できたと数えない。

Quint: `models/tooling/mutate_model.qnt` の `rejectedNeedsMbtMismatch` -/
theorem rejectedNeedsMbtMismatch (violated declared : Slice Std.U32) (mbt : Mbt) (e : Expectation)
    (h : mbt ≠ Declared e) : rejectedBy violated declared mbt e ⦃ r => r = false ⦄ := by
  apply WP.spec_mono (rejectedBy_spec violated declared mbt e)
  intro r hr
  cases r
  · rfl
  · exact absurd (hr.mp rfl).2 h

/-- 違反の集合と MBT の食い違いがどちらも宣言と一致すれば、拒否できたと数える。判定は「拒否しない」に退化して
いない。

Quint: `models/tooling/mutate_model.qnt` の `matchingMutantIsRejected` -/
theorem matchingMutantIsRejected (violated declared : Slice Std.U32) (e : Expectation)
    (h : violated.val = declared.val) : rejectedBy violated declared (Declared e) e ⦃ r => r = true ⦄ := by
  apply WP.spec_mono (rejectedBy_spec violated declared (Declared e) e)
  intro r hr
  exact hr.mpr ⟨h, rfl⟩

/-! ### 自己検査の対照

非形式の筋: 対照1は宣言の項目だけを別の項目に替える（`other_item`）。拒否できた変異の観測は、宣言どおりの
`Declared e` なので、項目の違う宣言とは一致せず、`rejectedNeedsMbtMismatch` から拒否されない。対照2 は宣言の
不変条件を1つ抜くので、回数の列が観測と違い、`rejectedNeedsSameInvariants` から拒否されない。
一方、宣言を見ずに「MBT が落ちれば拒否」と数える判定（`anyFailureRejects`）は、対照でも拒否してしまうので、
自己検査が失敗を報告する。 -/

/-- `other_item` は panic せず、action を保ったまま、宣言と違う項目を返す。 -/
@[step]
theorem other_item_spec (e : Expectation) :
    Expectation.other_item e ⦃ c => c.action = e.action ∧ c.item ≠ e.item ⦄ := by
  unfold Expectation.other_item
  obtain ⟨a, i⟩ := e
  step*

theorem declared_injective (e c : Expectation) (h : c.item ≠ e.item) : Declared e ≠ Declared c := by
  intro heq
  simp only [Declared, Mbt.Diverged.injEq, Mismatch.mk.injEq, Option.some.injEq] at heq
  exact h heq.2.symm

/-- 対照1。拒否できた変異の観測で、宣言の項目だけを替えると、拒否できたと判定されない。 -/
theorem controlItemIsNotRejected (violated declared : Slice Std.U32) (e c : Expectation) (hitem : c.item ≠ e.item) :
    rejectedBy violated declared (Declared e) c ⦃ r => r = false ⦄ :=
  rejectedNeedsMbtMismatch violated declared (Declared e) c (declared_injective e c hitem)

/-- 対照2。拒否できた変異の観測で、宣言の不変条件の回数を替えると、拒否できたと判定されない。 -/
theorem controlDropIsNotRejected (violated declared fewer : Slice Std.U32) (e : Expectation)
    (hrej : Rejects violated declared (Declared e) e) (hfewer : fewer.val ≠ declared.val) :
    rejectedBy violated fewer (Declared e) e ⦃ r => r = false ⦄ := by
  apply rejectedNeedsSameInvariants
  rw [hrej.1]
  exact fun h => hfewer h.symm

/-- 拒否できた変異の観測で、宣言を対照1（項目を替える）か対照2（不変条件を1つ抜く）に替えると、拒否できたと
判定されない。

Quint: `models/tooling/mutate_model.qnt` の `controlsAreNotRejected` -/
theorem controlsAreNotRejected (violated declared fewer : Slice Std.U32) (e c : Expectation)
    (hrej : Rejects violated declared (Declared e) e) (hitem : c.item ≠ e.item)
    (hfewer : fewer.val ≠ declared.val) :
    rejectedBy violated declared (Declared e) c ⦃ r => r = false ⦄ ∧
      rejectedBy violated fewer (Declared e) e ⦃ r => r = false ⦄ :=
  ⟨controlItemIsNotRejected violated declared e c hitem, controlDropIsNotRejected violated declared fewer e hrej hfewer⟩

/-- MBT が落ちれば拒否できたと数える判定。fraktor-rs #969 が戒めた退化で、宣言を見ない。 -/
def anyFailureRejects (_violated _declared : Slice Std.U32) (mbt : Mbt) (_e : Expectation) : Bool :=
  match mbt with
  | .Passed => false
  | _ => true

/-- MBT が宣言どおりに食い違った観測で、判定が `anyFailureRejects` に退化していれば、対照1 でも拒否できたと数えて
自己検査が失敗を報告し、退化していない今の判定は対照1 を拒否しない。 -/
theorem selfCheckCatchesAnyFailureJudge (violated declared : Slice Std.U32) (e : Expectation) :
    anyFailureRejects violated declared (Declared e) e = true ∧
      Expectation.other_item e ⦃ c =>
        anyFailureRejects violated declared (Declared e) c = true ∧
          rejectedBy violated declared (Declared e) c ⦃ r => r = false ⦄ ⦄ := by
  refine ⟨rfl, ?_⟩
  apply WP.spec_mono (other_item_spec e)
  intro c ⟨_, hitem⟩
  exact ⟨rfl, controlItemIsNotRejected violated declared e c hitem⟩

/-! ### 置き換えの数え方と、cargo test の出力の読み方

どの関数も、添字の読み出しの前に、ループの条件か `holds_at` が `true` のときの「`at + 長さ ≤ len`」で範囲を
確かめている。足し算は、長さ以下であることを確かめてから行う。測度は「終わり − 添字」で、各手で減る。 -/

open mutate_model.occurrence mutate_model.mismatch_at gate.bytes

/-- `Occurrence::of` のループは panic しない。数えた回数は、読んだ位置を超えない。 -/
@[step]
theorem of_loop_spec (text needle : Slice Std.U8) (count «first» «at» : Std.Usize) (hn : 0 < needle.length)
    (hc : count.val ≤ «at».val) (ha : «at».val ≤ text.length) :
    Occurrence.of_loop text needle count «first» «at» ⦃ _ => True ⦄ := by
  unfold Occurrence.of_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Std.Usize × Std.Usize) => text.length - p.2.2.val)
    (fun (p : Std.Usize × Std.Usize × Std.Usize) => p.1.val ≤ p.2.2.val ∧ p.2.2.val ≤ text.length)
  · rintro ⟨c, f, a⟩ ⟨hc', ha'⟩
    dsimp only at hc' ha'
    unfold Occurrence.of_loop.body
    step*
    have := b_post (by assumption)
    split <;> (step*; scalar_tac)
  · exact ⟨hc, ha⟩

/-- `Occurrence::of` は、どの文と置き換え元でも panic しない。 -/
theorem of_no_panic (text needle : Slice Std.U8) : Occurrence.of text needle ⦃ _ => True ⦄ := by
  unfold Occurrence.of
  step*

/-- `find_loop` は panic せず、見つけた位置は `from` 以上で、そこから型の長さが `end` 以内に収まる。 -/
@[step]
theorem find_loop_spec (text pattern : Slice Std.U8) («end» «from» : Std.Usize) (h : «end».val ≤ text.length) :
    find_loop text pattern «end» «from» ⦃ o => ∀ a, o = some a →
      «from».val ≤ a.val ∧ a.val + pattern.length ≤ «end».val ⦄ := by
  unfold find_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => «end».val - i.val) (fun (i : Std.Usize) => «from».val ≤ i.val)
  · intro i hi
    unfold find_loop.body
    step*
  · exact le_refl _

/-- `find` は panic せず、見つけた位置は `from` 以上で、そこから型の長さが範囲に収まる。 -/
@[step]
theorem find_spec (text : Slice Std.U8) («from» «end» : Std.Usize) (pattern : Slice Std.U8) :
    find text «from» «end» pattern ⦃ o => ∀ a, o = some a →
      «from».val ≤ a.val ∧ a.val + pattern.length ≤ «end».val ∧ a.val + pattern.length ≤ text.length ⦄ := by
  unfold find
  dsimp only
  split <;> step*

/-- `identifier_start` と `identifier_byte` は panic しない。 -/
@[step]
theorem identifier_start_spec (byte : Std.U8) : identifier_start byte ⦃ _ => True ⦄ := by
  unfold identifier_start
  step*

@[step]
theorem identifier_byte_spec (byte : Std.U8) : identifier_byte byte ⦃ _ => True ⦄ := by
  unfold identifier_byte
  step*

/-- `identifier_end_loop` は panic せず、`at` 以上 `end` 以下の位置を返す。 -/
@[step]
theorem identifier_end_loop_spec (text : Slice Std.U8) («end» «at» : Std.Usize) (h : «end».val ≤ text.length)
    (ha : «at».val ≤ «end».val) :
    identifier_end_loop text «end» «at» ⦃ r => «at».val ≤ r.val ∧ r.val ≤ «end».val ⦄ := by
  unfold identifier_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => «end».val - i.val)
    (fun (i : Std.Usize) => «at».val ≤ i.val ∧ i.val ≤ «end».val)
  · intro i hi
    unfold identifier_end_loop.body
    step*
  · exact ⟨le_refl _, ha⟩

/-- `identifier_end` は panic せず、`start` 以上で、`start` が終わり（`end` と長さの小さい方）以下なら終わり以下の
位置を返す。 -/
@[step]
theorem identifier_end_spec (text : Slice Std.U8) (start «end» : Std.Usize) :
    identifier_end text start «end» ⦃ r => start.val ≤ r.val ∧
      (start.val ≤ «end».val → start.val ≤ text.length → r.val ≤ «end».val ∧ r.val ≤ text.length) ⦄ := by
  unfold identifier_end
  dsimp only
  split <;> step*

/-- `find_marker` は panic せず、見つけた目印の後ろの位置は範囲に収まる。 -/
@[step]
theorem find_marker_spec (output : Slice Std.U8) («from» : Std.Usize) :
    find_marker output «from» ⦃ o => ∀ a s, o = some (a, s) →
      «from».val ≤ a.val ∧ s.val = a.val + PARSE_MARKER.length ∧ s.val ≤ output.length ⦄ := by
  unfold find_marker
  step*

/-- `find_action_taken` は panic せず、見つけた `Action taken: ` の後ろの位置は `end` 以下。 -/
@[step]
theorem find_action_taken_spec (output : Slice Std.U8) («from» «end» : Std.Usize) :
    find_action_taken output «from» «end» ⦃ o => ∀ a s, o = some (a, s) →
      «from».val ≤ a.val ∧ a.val < s.val ∧ s.val ≤ «end».val ∧ s.val ≤ output.length ⦄ := by
  unfold find_action_taken
  step*
  have hfound := o_post _ (by assumption)
  simp [ACTION_TAKEN] at hfound i1_post ⊢
  scalar_tac

/-- `marker_at` は panic せず、見つけた目印の後ろに action の名前が置ける。 -/
@[step]
theorem marker_at_spec (output : Slice Std.U8) :
    marker_at output ⦃ o => ∀ a, o = some a → a.val + PARSE_MARKER.length ≤ output.length ⦄ := by
  unfold marker_at marker_at_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => output.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold marker_at_loop.body
    step*
    obtain ⟨a, s⟩ := p
    have hfound := o_post a s (by assumption)
    simp [PARSE_MARKER] at hfound
    step*
  · trivial

/-- `last_action_loop` は、`end` が長さ以下なら panic しない。 -/
@[step]
theorem last_action_loop_spec (output : Slice Std.U8) («end» : Std.Usize) (found : Bool) (ls le f : Std.Usize)
    (_h : «end».val ≤ output.length) :
    last_action_loop output «end» found ls le f ⦃ _ => True ⦄ := by
  unfold last_action_loop
  apply loop.spec_decr_nat (fun (p : Bool × Std.Usize × Std.Usize × Std.Usize) => «end».val - p.2.2.2.val)
    (fun (_ : Bool × Std.Usize × Std.Usize × Std.Usize) => True)
  · rintro ⟨found', ls', le', f'⟩ _
    unfold last_action_loop.body
    step*
    obtain ⟨a, s⟩ := p
    have hfound := o_post a s (by assumption)
    step*
  · trivial

/-- `last_action` は、`end` が長さ以下なら panic しない。 -/
@[step]
theorem last_action_spec (output : Slice Std.U8) («end» : Std.Usize) (h : «end».val ≤ output.length) :
    last_action output «end» ⦃ _ => True ⦄ := by
  unfold last_action
  step*

/-- `terminator_len` は panic せず、0 か、`at` から数えて範囲に収まる長さを返す。 -/
@[step]
theorem terminator_len_spec (output : Slice Std.U8) («at» : Std.Usize) :
    terminator_len output «at» ⦃ n => n.val = 0 ∨ «at».val + n.val ≤ output.length ⦄ := by
  unfold terminator_len
  step*
  simp [GENERAL_PUNCTUATION] at *
  scalar_tac

/-- `space_len` は panic せず、0 か、`at` から数えて範囲に収まる長さを返す。 -/
@[step]
theorem space_len_spec (output : Slice Std.U8) («at» : Std.Usize) :
    space_len output «at» ⦃ n => n.val = 0 ∨ «at».val + n.val ≤ output.length ⦄ := by
  unfold space_len
  step*
  all_goals
    (simp [NO_BREAK_SPACE, OGHAM_SPACE_MARK, MEDIUM_MATHEMATICAL_SPACE, IDEOGRAPHIC_SPACE, BYTE_ORDER_MARK,
      GENERAL_PUNCTUATION] at *; scalar_tac)

/-- `skip_spaces` は panic せず、`at` 以上の位置を返し、`at` が長さ以下なら長さ以下の位置を返す。 -/
@[step]
theorem skip_spaces_spec (output : Slice Std.U8) («at» : Std.Usize) :
    skip_spaces output «at» ⦃ r => «at».val ≤ r.val ∧ («at».val ≤ output.length → r.val ≤ output.length) ⦄ := by
  unfold skip_spaces skip_spaces_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => output.length - i.val)
    (fun (i : Std.Usize) => «at».val ≤ i.val ∧ («at».val ≤ output.length → i.val ≤ output.length))
  · intro i hi
    unfold skip_spaces_loop.body
    step*
    rcases len_post with h0 | hle <;> scalar_tac
  · simp

/-- `next_line` は panic せず、見つけた次の行の位置は `from` より後で、長さ以下。 -/
@[step]
theorem next_line_spec (output : Slice Std.U8) («from» : Std.Usize) :
    next_line output «from» ⦃ o => ∀ n, o = some n → «from».val < n.val ∧ n.val ≤ output.length ⦄ := by
  unfold next_line next_line_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => output.length - i.val) (fun (i : Std.Usize) => «from».val ≤ i.val)
  · intro i hi
    unfold next_line_loop.body
    step*
    rcases len_post with h0 | hle
    · scalar_tac
    · intro n hn
      cases hn
      scalar_tac
  · simp

/-- `field_at` は panic しない。 -/
@[step]
theorem field_at_spec (output : Slice Std.U8) (line : Std.Usize) : field_at output line ⦃ _ => True ⦄ := by
  unfold field_at
  step*

/-- `first_field` は panic しない。 -/
@[step]
theorem first_field_spec (output : Slice Std.U8) («from» : Std.Usize) : first_field output «from» ⦃ _ => True ⦄ := by
  unfold first_field first_field_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => output.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold first_field_loop.body
    step*
  · trivial

/-- `MismatchAt::read` は、どの出力でも panic しない。 -/
theorem read_no_panic (output : Slice Std.U8) : MismatchAt.read output ⦃ _ => True ⦄ := by
  unfold MismatchAt.read
  step*

/-! ### CI で変異検査を走らせるか -/

open mutate_model.changes.decide mutate_model.changes.observations mutate_model.changes.reason
open mutate_model.changes.step mutate_model.changes.need mutate_model.changes.relevant

/-- `base` が空か `0`（ASCII 48）だけからなる。 -/
def EmptyOrZeros (base : Slice Std.U8) : Prop :=
  ∀ i : Nat, (h : i < base.length) → base.val[i] = 48#u8

/-- `names_commit_loop` は panic せず、`base` が空か `0` だけのときだけ `false` を返す。 -/
theorem names_commit_loop_spec (base : Slice Std.U8) (index : Std.Usize)
    (h : index.val ≤ base.length)
    (hpre : ∀ j : Nat, (hj : j < index.val) → base.val[j]'(by scalar_tac) = 48#u8) :
    names_commit_loop base index ⦃ r => r = false ↔ EmptyOrZeros base ⦄ := by
  unfold names_commit_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => base.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ base.length ∧ ∀ j : Nat, (hj : j < i.val) → base.val[j]'(by scalar_tac) = 48#u8)
  · rintro i ⟨hi, hipre⟩
    unfold names_commit_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ b, hb ⟩
      split
      · rename_i hne
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hall
        have h48 := hall i.val (by scalar_tac)
        have hb48 : b = 48#u8 := by simpa [hb] using h48
        simp [hb48] at hne
      · rename_i heq
        have hb48 : b = 48#u8 := UScalar.eq_of_val_eq (by simpa using heq)
        step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro j hj
        by_cases hji : j < i.val
        · exact hipre j hji
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          simpa [hb] using hb48
    · rename_i hge
      have hil : i.val = base.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      intro j hj
      exact hipre j (by scalar_tac)
  · exact ⟨h, hpre⟩

/-- `names_commit` は panic せず、`base` が空か `0` だけのときだけ `false` を返す。 -/
@[step]
theorem names_commit_spec (base : Slice Std.U8) :
    names_commit base ⦃ r => r = false ↔ EmptyOrZeros base ⦄ :=
  names_commit_loop_spec base 0#usize (by simp) (by intro j hj; scalar_tac)

@[step]
theorem same_spec (text expected : Slice Std.U8) : same text expected ⦃ _ => True ⦄ := by
  unfold same
  step*

/-- 求めたものが、まだ観測していないものである。xtask は観測を1つずつ埋めるので、`decide` を呼ぶループは
観測の項目の数（2）以内で止まる。 -/
def NotObserved (o : Observations) : Need → Prop
  | .BaseIsCommit => o.base_is_commit = none
  | .RelevantChange => o.relevant_change = none

/-- `decide` はどの入力でも panic せず、求めるのはまだ観測していないものだけ。 -/
theorem decide_observe_spec (event base : Slice Std.U8) (o : Observations) :
    mutate_model.changes.decide.decide event base o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold mutate_model.changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [NotObserved, *])

/-- 比べられる base が無い（`base` が空か `0` だけ、または `base_is_commit = some false`）なら、
追加の観測を求めずに終了し、`Reason.runs` は `ok true` を返す。

Quint: `models/tooling/mutate_model.qnt` の `noBaseRuns` -/
theorem noBaseRuns (event base : Slice Std.U8) (o : Observations)
    (h : EmptyOrZeros base ∨ o.base_is_commit = some false) :
    mutate_model.changes.decide.decide event base o ⦃ s => ∃ r, s = .Finish r ∧ Reason.runs r = ok true ⦄ := by
  unfold mutate_model.changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (
    rcases h with hzero | hnot
    · simp [Reason.runs, hzero, *]
    · cases c <;> simp [Reason.runs, hnot, *]
  )

/-- 飛ばすのは、`base` が空でも `0` だけでもなく、コミットであることを観測し、関係するファイルが変わっていないことを観測したときだけ。

Quint: `models/tooling/mutate_model.qnt` の `skipNeedsNoRelevantChange` -/
theorem skipNeedsNoRelevantChange (event base : Slice Std.U8) (o : Observations) :
    mutate_model.changes.decide.decide event base o ⦃ s => ∀ r, s = .Finish r → Reason.runs r = ok false →
      ¬ EmptyOrZeros base ∧ o.base_is_commit = some true ∧ o.relevant_change = some false ⦄ := by
  unfold mutate_model.changes.decide.decide
  obtain ⟨c, r⟩ := o
  step*
  all_goals (cases c <;> cases r <;> simp [Reason.runs, *])

/-- `relevant` と `any_relevant` は panic しない。 -/
@[step]
theorem under_spec (path : Slice Std.U8) (start «end» : Std.Usize) (prefix_ : Slice Std.U8) :
    under path start «end» prefix_ ⦃ _ => True ⦄ := by
  unfold under
  step*

@[step]
theorem mutants_json_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    mutants_json path start «end» ⦃ _ => True ⦄ := by
  unfold mutants_json
  step*

@[step]
theorem relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) : relevant path start «end» ⦃ _ => True ⦄ := by
  unfold relevant
  step*

@[step]
theorem path_end_spec (changed : Slice Std.U8) (start : Std.Usize) (h : start.val ≤ changed.length) :
    path_end changed start ⦃ e => start.val ≤ e.val ∧ e.val ≤ changed.length ⦄ := by
  unfold path_end path_end_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val)
    (fun (i : Std.Usize) => start.val ≤ i.val ∧ i.val ≤ changed.length)
  · intro i hi
    unfold path_end_loop.body
    step*
  · exact ⟨le_refl _, h⟩

/-- `any_relevant` は、どの変更したファイルの一覧でも panic しない。 -/
theorem any_relevant_no_panic (changed : Slice Std.U8) : any_relevant changed ⦃ _ => True ⦄ := by
  unfold any_relevant any_relevant_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => changed.length - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold any_relevant_loop.body
    step*
  · trivial

end fraktory_tool_decision.MutateModel
