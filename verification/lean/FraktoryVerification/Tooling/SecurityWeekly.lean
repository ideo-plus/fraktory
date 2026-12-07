import FraktoryVerification.Generated.FraktoryToolDecision
import FraktoryVerification.Tooling.Gate
import FraktoryVerification.Tooling.MutateModel
import FraktoryVerification.Tooling.Workflow
open Aeneas Aeneas.Std Result

/-!
`security.yml` と `verification-weekly.yml` の判断（`fraktory_tool_decision::workflow::trivy` と
`fraktory_tool_decision::workflow::weekly`）の証明。

翻訳元の Quint のモデルは `models/tooling/security_weekly.qnt` で、定理の名前はその不変条件の名前に合わせる。各定理の
`Quint:` の行が、対応する不変条件を指す。

| Quint の不変条件 | 定理 |
| --- | --- |
| `trivyMissingReportFails` | `trivyMissingReportFails` |
| `trivyFoundIffCounted`、`trivyCleanWithoutCounted` | `trivyFoundIffCounted` |
| `trivyCountsAreCountedFindings` | `trivyCountsAreCountedFindings` |
| `trivyMisconfigurationNeedsFail` | `trivyMisconfigurationNeedsFail`、`counted_spec` |
| `trivyFoundIffTableHasRows` | `trivyFoundIffTableHasRows` |
| `changesOtherEventsRun` | `changesOtherEventsRun` |
| `changesScheduleAsksPrevious` | `changesScheduleAsksPrevious` |
| `changesSameHeadSkips`、`changesMovedRuns` | `changesSameHeadSkips` |
| `changesSkipNeedsSameHead` | `changesSkipNeedsSameHead` |
| `veilReadsTheLastNumber` | `veilReadsADigitRun`（読んだ範囲が空でない数字の並びで、ログに収まることまで。前後の文字列と、最後の一致であることは証明しない） |
| `veilIgnoresMalformedLines` | 証明しない（行の中身の読み方は MBT と proptest で確かめる） |
| `veilTotalIsEndMinusStart` | `veilTotalIsEndMinusStart` |
| `veilNoMarkerUnknown` | `veilNoMarkerUnknown` |
| `veilSplitSumsToTotal` | `veilSplitSumsToTotal` |
| `reportSelectsFailureAndCancelled` | `reportSelectsFailureAndCancelled` |
| `reportKeepsTheOrder` | 証明しない（needs の順に読むのは xtask なので、前の jq との照合のテストで確かめる） |

Quint には panic が無いので、「どの入力でも panic しない」は Lean だけで示す（各 `*_spec` と `*_no_panic`）。

モデルの側の定義（`Counted`、`CountOf`、`FailBytes` など）は、Rust の関数を参照せずに `security_weekly.qnt` を写して
ここに直接書く。Rust の側を壊すと証明が落ちるようにするためである。
-/

namespace fraktory_tool_decision.SecurityWeekly

open workflow.trivy.section workflow.trivy.finding workflow.trivy.decide workflow.trivy.occurrences
open workflow.trivy.verdict
open fraktory_tool_decision.Workflow

/-! ### Trivy の結果を数えるか -/

/-- `FAIL` の4バイト（ASCII）。Rust の定数を参照せずに書く。 -/
def FailBytes : List Std.U8 := [70#u8, 65#u8, 73#u8, 76#u8]

theorem fail_bytes : FAIL.val = FailBytes := by
  unfold FAIL FailBytes
  rfl

/-- 数える結果。脆弱性と秘密の全部と、Status がちょうど `FAIL` の設定の誤り（`security_weekly.qnt` の `counted`）。 -/
def Counted (f : Finding) : Prop :=
  match f.section with
  | .Misconfiguration => f.status_fail = true
  | .Vulnerability => True
  | .Secret => True

instance (f : Finding) : Decidable (Counted f) := by
  unfold Counted
  split <;> infer_instance

/-- `counted` は panic せず、数える結果のときだけ `true` を返す。 -/
@[step]
theorem counted_spec (f : Finding) : Finding.counted f ⦃ b => b = true ↔ Counted f ⦄ := by
  unfold Finding.counted Counted
  split <;> simp [*]

/-- `Finding::new` は panic せず、Status がちょうど `FAIL` のときだけ `status_fail` を立てる。 -/
@[step]
theorem new_spec (s : Section) (status : Slice Std.U8) (id : Std.U32) :
    Finding.new s status id ⦃ f => f.section = s ∧ f.id = id ∧ (f.status_fail = true ↔ status.val = FailBytes) ⦄ := by
  unfold Finding.new
  rw [← fail_bytes]
  step*

/-- 設定の誤りを数えるのは Status がちょうど `FAIL` のときだけで、脆弱性と秘密は Status に関係なく数える。

Quint: `models/tooling/security_weekly.qnt` の `trivyMisconfigurationNeedsFail` -/
theorem trivyMisconfigurationNeedsFail (s : Section) (status : Slice Std.U8) (id : Std.U32) :
    Finding.new s status id ⦃ f => Counted f ↔ (s = .Misconfiguration → status.val = FailBytes) ⦄ := by
  apply WP.spec_mono (new_spec s status id)
  rintro f ⟨hs, _, hf⟩
  unfold Counted
  rw [hs]
  cases s <;> simp [hf]

/-! 非形式の筋: `any_counted` のループは「`index` より前に数える結果は無い」を保つ。数える結果を見つけたら `true`、
最後まで進んだら前置きが列全体なので `false`。測度は「長さ − 添字」。 -/

theorem any_counted_loop_spec (findings : Slice Finding) (index : Std.Usize) (h : index.val ≤ findings.length)
    (hpre : ∀ j (hj : j < index.val), ¬ Counted (findings.val[j]'(by scalar_tac))) :
    any_counted_loop findings index ⦃ b => b = true ↔ ∃ f ∈ findings.val, Counted f ⦄ := by
  unfold any_counted_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => findings.length - i.val)
    (fun (i : Std.Usize) => ∃ (hi : i.val ≤ findings.length), ∀ j (hj : j < i.val),
      ¬ Counted (findings.val[j]'(by scalar_tac)))
  · rintro i ⟨hi, hipre⟩
    unfold any_counted_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      have hmem : x ∈ findings.val := by rw [hx]; apply List.getElem_mem
      step as ⟨ b, hb ⟩
      split
      · rename_i hbt
        simp only [WP.spec_ok, true_iff]
        exact ⟨x, hmem, hb.mp hbt⟩
      · rename_i hbf
        step as ⟨ i', hi' ⟩
        refine ⟨⟨by scalar_tac, ?_⟩, by scalar_tac⟩
        intro j hj
        by_cases hji : j < i.val
        · exact hipre j hji
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hx]
          exact fun hc => hbf (hb.mpr hc)
    · rename_i hge
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨f, hf, hc⟩
      obtain ⟨j, hj, rfl⟩ := List.getElem_of_mem hf
      exact hipre j (by scalar_tac) hc
  · exact ⟨h, hpre⟩

@[step]
theorem any_counted_spec (findings : Slice Finding) :
    any_counted findings ⦃ b => b = true ↔ ∃ f ∈ findings.val, Counted f ⦄ :=
  any_counted_loop_spec findings 0#usize (by simp) (by simp)

/-- 結果が無いか空なら、どの結果でも MissingReport にする（失敗にし、件数を出さない）。

Quint: `models/tooling/security_weekly.qnt` の `trivyMissingReportFails` -/
theorem trivyMissingReportFails (findings : Slice Finding) :
    workflow.trivy.decide.decide false findings ⦃ v => v = .MissingReport ⦄ := by
  unfold workflow.trivy.decide.decide
  simp

/-- 結果があれば、数える結果があるときだけ Found にし、無ければ Clean にする。

Quint: `models/tooling/security_weekly.qnt` の `trivyFoundIffCounted`、`trivyCleanWithoutCounted` -/
theorem trivyFoundIffCounted (findings : Slice Finding) :
    workflow.trivy.decide.decide true findings ⦃ v =>
      (v = .Found ↔ ∃ f ∈ findings.val, Counted f) ∧ (v = .Clean ↔ ¬ ∃ f ∈ findings.val, Counted f) ⦄ := by
  unfold workflow.trivy.decide.decide
  step*

/-- 失敗にしないのは Clean のときだけ。 -/
theorem passes_spec (v : Verdict) : Verdict.passes v ⦃ b => b = true ↔ v = .Clean ⦄ := by
  unfold Verdict.passes
  cases v <;> simp

/-- ID ごとの件数のモデル。数える結果のうち、その ID のものの数。 -/
def CountOf (l : List Finding) (id : Std.U32) : Nat := l.countP (fun f => decide (Counted f ∧ f.id = id))

/-! 非形式の筋: `occurrences` のループは「`count` は `index` より前の数える結果のうち ID が等しいものの数で、
`count ≤ index ≤ 長さ`」を保つ。1 足すのは `count < index + 1 ≤ 長さ` のときだけなので、あふれない。 -/

theorem occurrences_loop_spec (findings : Slice Finding) (id : Std.U32) (count index : Std.Usize)
    (h : index.val ≤ findings.length) (hc : count.val = CountOf (findings.val.take index.val) id) :
    occurrences_loop findings id count index ⦃ r => r.val = CountOf findings.val id ⦄ := by
  unfold occurrences_loop
  apply loop.spec_decr_nat (fun ((_, i) : Std.Usize × Std.Usize) => findings.length - i.val)
    (fun ((c, i) : Std.Usize × Std.Usize) =>
      i.val ≤ findings.length ∧ c.val = CountOf (findings.val.take i.val) id)
  · rintro ⟨c, i⟩ ⟨hi, hci⟩
    unfold occurrences_loop.body
    dsimp only
    have hle : CountOf (findings.val.take i.val) id ≤ i.val := by
      unfold CountOf
      have := List.countP_le_length (p := fun f => decide (Counted f ∧ f.id = id)) (l := findings.val.take i.val)
      simp only [List.length_take] at this
      scalar_tac
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      have htake : findings.val.take (i.val + 1) = findings.val.take i.val ++ [x] := by
        rw [hx]
        exact MutateModel.take_succ_of_lt _ _ (by scalar_tac)
      step as ⟨ b, hb ⟩
      by_cases hcx : Counted x ∧ x.id = id
      · have hbt : b = true := hb.mpr hcx.1
        have hstep : CountOf (findings.val.take (i.val + 1)) id = CountOf (findings.val.take i.val) id + 1 := by
          unfold CountOf
          rw [htake, List.countP_append]
          simp [hcx]
        simp only [hbt, hcx.2, ite_true]
        step as ⟨ c', hc' ⟩
        step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        rw [hi', hc', hci, hstep]
      · have hstep : CountOf (findings.val.take (i.val + 1)) id = CountOf (findings.val.take i.val) id := by
          unfold CountOf
          rw [htake, List.countP_append]
          simp [hcx]
        have hkeep : (if b = true then (if x.id = id then c + 1#usize else ok c) else ok c) = ok c := by
          by_cases hbt : b = true
          · have hxc : Counted x := hb.mp hbt
            have hxid : ¬ x.id = id := fun he => hcx ⟨hxc, he⟩
            simp [hbt, hxid]
          · simp [hbt]
        rw [hkeep]
        step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        rw [hi', hci, hstep]
    · rename_i hge
      have hall : i.val = findings.length := by scalar_tac
      simp only [WP.spec_ok]
      rw [hci, hall, List.take_of_length_le (le_of_eq rfl)]
  · exact ⟨h, hc⟩

/-- `occurrences` は panic せず、その ID の数える結果の数を返す。

Quint: `models/tooling/security_weekly.qnt` の `trivyCountsAreCountedFindings` -/
@[step]
theorem trivyCountsAreCountedFindings (findings : Slice Finding) (id : Std.U32) :
    occurrences findings id ⦃ r => r.val = CountOf findings.val id ⦄ :=
  occurrences_loop_spec findings id 0#usize 0#usize (by simp) (by simp [CountOf])

/-- 数える結果があることと、件数の表に1行以上あること（ある ID の件数が正）は同じ。xtask は件数が正の ID だけを
表に書くので、失敗にするのは表に行があるときだけになる。

Quint: `models/tooling/security_weekly.qnt` の `trivyFoundIffTableHasRows` -/
theorem trivyFoundIffTableHasRows (findings : Slice Finding) :
    workflow.trivy.decide.decide true findings ⦃ v => v = .Found ↔ ∃ id, 0 < CountOf findings.val id ⦄ := by
  apply WP.spec_mono (trivyFoundIffCounted findings)
  rintro v ⟨hf, _⟩
  rw [hf]
  unfold CountOf
  constructor
  · rintro ⟨f, hf, hc⟩
    exact ⟨f.id, List.countP_pos_iff.mpr ⟨f, hf, by simp [hc]⟩⟩
  · rintro ⟨id, hpos⟩
    obtain ⟨f, hf, hc⟩ := List.countP_pos_iff.mp hpos
    exact ⟨f, hf, (of_decide_eq_true hc).1⟩

/-! ### schedule で main が進んだか -/

open workflow.weekly.decide workflow.weekly.reason workflow.weekly.step

/-- `schedule` の8バイト（ASCII）。Rust の定数を参照せずに書く。 -/
def ScheduleBytes : List Std.U8 := [115#u8, 99#u8, 104#u8, 101#u8, 100#u8, 117#u8, 108#u8, 101#u8]

theorem schedule_bytes : SCHEDULE.val = ScheduleBytes := by
  unfold SCHEDULE ScheduleBytes
  rfl

/-- `runs` は panic せず、動かさないのは Unchanged のときだけ。 -/
@[step]
theorem runs_spec (r : Reason) : Reason.runs r ⦃ b => b = true ↔ r ≠ .Unchanged ⦄ := by
  unfold Reason.runs
  cases r <;> simp

/-- schedule でなければ、前回の run を読まずに動かす（NotScheduled）。

Quint: `models/tooling/security_weekly.qnt` の `changesOtherEventsRun` -/
theorem changesOtherEventsRun (event current : Slice Std.U8) (previous : Option (Slice Std.U8))
    (h : event.val ≠ ScheduleBytes) :
    workflow.weekly.decide.decide event current previous ⦃ s => s = .Finish .NotScheduled ⦄ := by
  unfold workflow.weekly.decide.decide
  rw [← schedule_bytes] at h
  step*

/-- schedule で、前回の run をまだ読んでいなければ、それを求める。読んだ後にもう一度求めることはない。

Quint: `models/tooling/security_weekly.qnt` の `changesScheduleAsksPrevious` -/
theorem changesScheduleAsksPrevious (event current : Slice Std.U8) (h : event.val = ScheduleBytes) :
    workflow.weekly.decide.decide event current none ⦃ s => s = .ObservePrevious ⦄ := by
  unfold workflow.weekly.decide.decide
  rw [← schedule_bytes] at h
  step*

/-- 前回の run を読んだ後は、どのイベントでも終了する。xtask のループは観測の項目の数（1）以内で止まる。 -/
theorem changes_observed_finishes (event current previous : Slice Std.U8) :
    workflow.weekly.decide.decide event current (some previous) ⦃ s => s ≠ .ObservePrevious ⦄ := by
  unfold workflow.weekly.decide.decide
  step*

/-- schedule で、前回の head と今の main が同じなら動かさず（Unchanged）、違えば動かす（Moved）。前回の run が無い
（空）も、今の main が空でなければ違うとみなす。

Quint: `models/tooling/security_weekly.qnt` の `changesSameHeadSkips`、`changesMovedRuns` -/
theorem changesSameHeadSkips (event current previous : Slice Std.U8) (h : event.val = ScheduleBytes) :
    workflow.weekly.decide.decide event current (some previous) ⦃ s =>
      s = .Finish (if previous.val = current.val then .Unchanged else .Moved) ⦄ := by
  unfold workflow.weekly.decide.decide
  rw [← schedule_bytes] at h
  step*

/-- 動かさない（Unchanged）のは、schedule で、前回の head を読み、それが今の main と同じときだけ。

Quint: `models/tooling/security_weekly.qnt` の `changesSkipNeedsSameHead` -/
theorem changesSkipNeedsSameHead (event current : Slice Std.U8) (previous : Option (Slice Std.U8)) :
    workflow.weekly.decide.decide event current previous ⦃ s => s = .Finish .Unchanged →
      event.val = ScheduleBytes ∧ ∃ p, previous = some p ∧ p.val = current.val ⦄ := by
  unfold workflow.weekly.decide.decide
  rw [← schedule_bytes]
  step*

/-! ### Veil のログ -/

open workflow.weekly.log workflow.weekly.durations workflow.queue_ref gate.bytes

/-- ASCII の数字。 -/
def Digit (b : Std.U8) : Prop := 48 ≤ b.val ∧ b.val ≤ 57

/-- `digit` は panic せず、ASCII の数字のときだけ `true` を返す。 -/
theorem digit_content_spec (b : Std.U8) : digit b ⦃ r => r = true ↔ Digit b ⦄ := by
  unfold digit Digit
  step*

/-! 非形式の筋: `digits_end` のループは「`start` から `i` の手前までが数字で、`start ≤ i ≤ 長さ`」を保つ。
数字でない文字か終わりで止まり、そのときの `i` を返す。 -/

theorem digits_end_loop_digits_spec (log : Slice Std.U8) (start i : Std.Usize) (hs : start.val ≤ i.val)
    (hi : i.val ≤ log.length)
    (hpre : ∀ j (hj : j < log.length), start.val ≤ j → j < i.val → Digit (log.val[j]'(by scalar_tac))) :
    digits_end_loop log i ⦃ r => start.val ≤ r.val ∧ r.val ≤ log.length ∧
      ∀ j (hj : j < log.length), start.val ≤ j → j < r.val → Digit (log.val[j]'(by scalar_tac)) ⦄ := by
  unfold digits_end_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => log.length + 1 - k.val)
    (fun (k : Std.Usize) => start.val ≤ k.val ∧ k.val ≤ log.length ∧
      ∀ j (hj : j < log.length), start.val ≤ j → j < k.val → Digit (log.val[j]'(by scalar_tac)))
  · rintro k ⟨hsk, hk, hkpre⟩
    unfold digits_end_loop.body
    dsimp only
    split
    · rename_i hlt
      step as ⟨ x, hx ⟩
      have hd := digit_content_spec x
      apply WP.spec_bind hd
      intro b hb
      split
      · rename_i hbt
        step as ⟨ k', hk' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hsj hjk
        by_cases hjk' : j < k.val
        · exact hkpre j hj hsj hjk'
        · have hjeq : j = k.val := by scalar_tac
          subst hjeq
          have := hb.mp hbt
          rw [hx] at this
          exact this
      · simp only [WP.spec_ok]
        exact ⟨hsk, hk, hkpre⟩
    · simp only [WP.spec_ok]
      exact ⟨hsk, hk, hkpre⟩
  · exact ⟨hs, hi, hpre⟩

/-- 読んだ範囲は、ログに収まる空でない数字の並び。 -/
def DigitRun (log : Slice Std.U8) (r : Option (Std.Usize × Std.Usize)) : Prop :=
  ∀ s e, r = some (s, e) → s.val < e.val ∧ e.val ≤ log.length ∧
    ∀ j (hj : j < log.length), s.val ≤ j → j < e.val → Digit (log.val[j]'(by scalar_tac))

/-- `number_at` は panic せず、読んだ範囲はログに収まる空でない数字の並び。 -/
@[step]
theorem number_at_spec (log : Slice Std.U8) («at» : Std.Usize) («prefix» suffix : Slice Std.U8) :
    number_at log «at» «prefix» suffix ⦃ r => DigitRun log r ⦄ := by
  unfold number_at
  step as ⟨ b, hb ⟩
  split
  · rename_i hbt
    have hfit := hb hbt
    step as ⟨ start, hstart ⟩
    apply WP.spec_bind (digits_end_loop_digits_spec log start start (le_refl _) (by scalar_tac)
      (fun j _ h1 h2 => absurd h2 (by scalar_tac)))
    rintro e ⟨hse, hel, hdig⟩
    split
    · simp [DigitRun]
    · rename_i hne
      step as ⟨ b1, hb1 ⟩
      split
      · simp only [WP.spec_ok, DigitRun, Option.some.injEq, Prod.mk.injEq]
        rintro s e' ⟨rfl, rfl⟩
        refine ⟨?_, hel, hdig⟩
        have : start.val ≠ e.val := fun h => hne (UScalar.eq_of_val_eq h.symm)
        scalar_tac
      · simp [DigitRun]
  · simp [DigitRun]

/-! 非形式の筋: `last_number` のループは「`found` は空か、ログに収まる空でない数字の並び」を保つ。`number_at` が
返した範囲で置き換えるか、そのまま残すので、どちらでも保たれる。 -/

theorem last_number_loop_spec (log «prefix» suffix : Slice Std.U8) (found : Option (Std.Usize × Std.Usize))
    («at» : Std.Usize) (hf : DigitRun log found) :
    last_number_loop log «prefix» suffix found «at» ⦃ r => DigitRun log r ⦄ := by
  unfold last_number_loop
  apply loop.spec_decr_nat (fun ((_, i) : Option (Std.Usize × Std.Usize) × Std.Usize) => log.length + 1 - i.val)
    (fun ((f, _) : Option (Std.Usize × Std.Usize) × Std.Usize) => DigitRun log f)
  · rintro ⟨f, i⟩ hfi
    unfold last_number_loop.body
    dsimp only
    split
    · step as ⟨ o, ho ⟩
      split
      · step as ⟨ i', hi' ⟩
        exact ⟨hfi, by scalar_tac⟩
      · step as ⟨ i', hi' ⟩
        exact ⟨ho, by scalar_tac⟩
    · simp only [WP.spec_ok]
      exact hfi
  · exact hf

/-- 読む数は、ログに収まる空でない数字の並び。3つの項目（Veil 報告の時間、到達状態数、探索の時間）のどれでも同じ。
どれも panic しない。

Quint: `models/tooling/security_weekly.qnt` の `veilReadsTheLastNumber`（読んだ範囲が数字の並びであることまで） -/
theorem veilReadsADigitRun (log «prefix» suffix : Slice Std.U8) :
    last_number log «prefix» suffix ⦃ r => DigitRun log r ⦄ :=
  last_number_loop_spec log «prefix» suffix none 0#usize (by simp [DigitRun])

theorem checker_ms_spec (log : Slice Std.U8) : checker_ms log ⦃ r => DigitRun log r ⦄ := by
  unfold checker_ms
  step*
  exact veilReadsADigitRun log _ _

theorem explored_states_spec (log : Slice Std.U8) : explored_states log ⦃ r => DigitRun log r ⦄ := by
  unfold explored_states
  step*
  exact veilReadsADigitRun log _ _

theorem explore_ms_spec (log : Slice Std.U8) : explore_ms log ⦃ r => DigitRun log r ⦄ := by
  unfold explore_ms
  step*
  exact veilReadsADigitRun log _ _

/-- `starts_checker` は panic しない。 -/
theorem starts_checker_no_panic (line : Slice Std.U8) : starts_checker line ⦃ _ => True ⦄ := by
  unfold starts_checker starts_checker_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => line.length + 1 - i.val) (fun (_ : Std.Usize) => True)
  · intro i _
    unfold starts_checker_loop.body
    step*
  · trivial

/-- i64 の引き算の結果。収まれば差で、収まらないときだけ `none`。 -/
def SubOf (x y : Std.I64) (r : Option Std.I64) : Prop :=
  (∀ t, r = some t → t.val = x.val - y.val) ∧ (r = none → ¬ (I64.min ≤ x.val - y.val ∧ x.val - y.val ≤ I64.max))

theorem sub_of (x y : Std.I64) : SubOf x y (I64.checked_sub x y) := by
  have h := I64.checked_sub_bv_spec x y
  unfold SubOf I64.checked_sub
  cases hc : core.num.checked_sub_IScalar x y with
  | none =>
    rw [hc] at h
    exact ⟨by simp, fun _ => h⟩
  | some z =>
    rw [hc] at h
    refine ⟨?_, by simp⟩
    rintro t ⟨⟩
    exact h.2.2.1

/-- 合計は、i64 に収まる限り終了 − 開始。収まらないときだけ分からない（n/a）。時計が戻れば負になる。どの入力でも
panic しない。

Quint: `models/tooling/security_weekly.qnt` の `veilTotalIsEndMinusStart` -/
theorem veilTotalIsEndMinusStart (start «end» : Std.I64) (checker : Option Std.I64) :
    Durations.of start checker «end» ⦃ d => SubOf «end» start d.total ⦄ := by
  unfold Durations.of
  simp only [Aeneas.Std.lift, bind_ok]
  cases checker <;> simp only [WP.spec_ok] <;> exact sub_of «end» start

/-- チェッカーの起動の行が無ければ、構築と探索の時間は分からない（n/a）。

Quint: `models/tooling/security_weekly.qnt` の `veilNoMarkerUnknown` -/
theorem veilNoMarkerUnknown (start «end» : Std.I64) :
    Durations.of start none «end» ⦃ d => d.build = none ∧ d.check = none ⦄ := by
  unfold Durations.of
  simp only [Aeneas.Std.lift, bind_ok, WP.spec_ok, and_self]

/-- 起動の行があれば、構築と探索の時間の和が合計になる（3つとも i64 に収まるとき）。

Quint: `models/tooling/security_weekly.qnt` の `veilSplitSumsToTotal` -/
theorem veilSplitSumsToTotal (start checker «end» : Std.I64) :
    Durations.of start (some checker) «end» ⦃ d => ∀ b k t, d.build = some b → d.check = some k →
      d.total = some t → b.val + k.val = t.val ⦄ := by
  unfold Durations.of
  simp only [Aeneas.Std.lift, bind_ok, WP.spec_ok]
  intro b k t hb hk ht
  rw [(sub_of checker start).1 b hb, (sub_of «end» checker).1 k hk, (sub_of «end» start).1 t ht]
  ring

/-! ### issue に載せるジョブ -/

open workflow.weekly.failed

/-- `failure` の7バイトと `cancelled` の9バイト（ASCII）。Rust の定数を参照せずに書く。 -/
def FailureBytes : List Std.U8 := [102#u8, 97#u8, 105#u8, 108#u8, 117#u8, 114#u8, 101#u8]
def CancelledBytes : List Std.U8 := [99#u8, 97#u8, 110#u8, 99#u8, 101#u8, 108#u8, 108#u8, 101#u8, 100#u8]

theorem failure_bytes : FAILURE.val = FailureBytes := by
  unfold FAILURE FailureBytes
  rfl

theorem cancelled_bytes : CANCELLED.val = CancelledBytes := by
  unfold CANCELLED CancelledBytes
  rfl

/-- `failed` は panic せず、結果がちょうど `failure` か `cancelled` のときだけ `true` を返す。

Quint: `models/tooling/security_weekly.qnt` の `reportSelectsFailureAndCancelled` -/
theorem reportSelectsFailureAndCancelled (result : Slice Std.U8) :
    failed result ⦃ b => b = true ↔ result.val = FailureBytes ∨ result.val = CancelledBytes ⦄ := by
  unfold failed
  rw [← failure_bytes, ← cancelled_bytes]
  step*

end fraktory_tool_decision.SecurityWeekly
