import FraktoryVerification.Generated.FraktoryToolDecision
open Aeneas Aeneas.Std Result

/-!
マージの判断（`scripts/takt/merge-pr.sh` が呼ぶ `cargo xtask merge-pr` の `merge_pr::decide`）が、
どの入力でも panic せず、マージに進むのは必須の検査がすべて通ったときだけで、マージは読んだ PR の HEAD に
固定することを示す。マージキューのある base では `gh pr merge` を使わずにキューに入れ、PR がキューに入れば
PARTIAL_SUCCESS を返すこと（#65）と、再評価の実行を読み直すのは期限の前だけであること（#61）も示す。
結果の語の表と、マージの前に通るべき条件は、Rust の関数を参照せずにここに直接書く。
Rust の側を壊すと証明が落ちるようにするためである。

参照モデルは `models/tooling/merge_pr.qnt` で、各定理の `Quint:` の行が、同じ性質を表す不変条件を指す。
-/

namespace fraktory_tool_decision

deriving instance DecidableEq for merge_pr.bucket.Bucket

open merge_pr.commit_id merge_pr.check_state merge_pr.bucket merge_pr.reason merge_pr.outcome
open merge_pr.step merge_pr.need merge_pr.observations merge_pr.request merge_pr.pull_request
open merge_pr.required_checks merge_pr.required_check merge_pr.review_threads merge_pr.reevaluation
open merge_pr.run_conclusion merge_pr.activity merge_pr.auto_merge merge_pr.plain_merge
open merge_pr.merge_queue merge_pr.enqueue merge_pr.run_read merge_pr.run_wait

/-- 理由ごとの結果の語。`merge-pr.sh` の冒頭の約束（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL）の表。 -/
def OutcomeOf : Reason → Outcome
  | .DryRunPassed | .MergedByAutoMerge | .Merged => .Success
  | .AddedToMergeQueue | .AlreadyInMergeQueue | .AutoMergeEnabled => .PartialSuccess
  | .CheckNotFinished _ | .ReevaluationTimedOut | .ReevaluationNotSuccessful | .ActivityAfterReevaluation => .Retry
  | _ => .Fail

/-- マージの前に通るべき条件。PR が OPEN で、その HEAD が `head`。番号を渡さなければ手元の HEAD も `head`。
必須のチェックがどちらも成功し、スレッドが 100 件以下で未解決が 0。再評価が success で作成時刻を読めて、
その後のコメントやレビューが 0 件。 -/
def PassesBeforeMerge (r : Request) (o : Observations) (head : CommitId) : Prop :=
  o.pull_request = some (.Open head) ∧
  (r.number_given = false → o.local_head = some head) ∧
  (∃ c : RequiredChecks, o.required_checks = some c ∧ c.ci_gate = .Passed ∧ c.unresolved_comments = .Passed) ∧
  (∃ t : ReviewThreads, o.review_threads = some t ∧ t.total.val ≤ 100 ∧ t.unresolved.val = 0) ∧
  o.reevaluation = some (.Completed .Success true) ∧
  (∃ n : Std.U64, o.activity = some (.Count n) ∧ n.val = 0)

/-- マージを確かめた。`--auto` でマージされたか、`--auto` を拒まれた後の通常のマージでマージされた。 -/
def MergeConfirmed (o : Observations) : Prop :=
  (∃ q e, o.auto_merge = some (.Accepted true q e)) ∨
  (o.auto_merge = some .Rejected ∧ o.plain_merge = some .Merged)

/-- マージの前の条件を通り、`--dry-run` でなく、マージの最後の観測が PR はマージキューにあると言っている。
すでにキューにあったか、キューに入れたことを確かめたか、`--auto` がマージせずにキューに入れたか、`--auto` を
拒まれた後の通常のマージがキューに入れた。 -/
def QueuedAfterEveryCheck (r : Request) (o : Observations) : Prop :=
  r.dry_run = false ∧ (∃ h, PassesBeforeMerge r o h) ∧
  (o.merge_queue = some .Queued ∨
    (o.merge_queue = some .Required ∧ o.enqueue = some .Queued) ∨
    (o.merge_queue = some .NotRequired ∧ ∃ e, o.auto_merge = some (.Accepted false true e)) ∨
    (o.merge_queue = some .NotRequired ∧ o.auto_merge = some .Rejected ∧ o.plain_merge = some .Queued))

/-- 求めたものが、まだ観測していないものである。 -/
def NotObserved (o : Observations) : Need → Prop
  | .PullRequest => o.pull_request = none
  | .LocalHead => o.local_head = none
  | .RequiredChecks => o.required_checks = none
  | .ReviewThreads => o.review_threads = none
  | .Reevaluation => o.reevaluation = none
  | .ActivityAfterReevaluation => o.activity = none
  | .MergeQueue => o.merge_queue = none
  | .Enqueue _ => o.enqueue = none
  | .AutoMerge _ => o.auto_merge = none
  | .PlainMerge _ => o.plain_merge = none

/-- 1つのチェックの実行の bucket の要約。実行が無いか pending があれば終わっていない。そうでなければ、
pass でないものがあれば失敗、すべて pass なら成功。 -/
def Summary (l : List Bucket) : CheckState :=
  if l = [] ∨ Bucket.Pending ∈ l then .NotFinished
  else if ∀ b ∈ l, b = Bucket.Pass then .Passed
  else .Failed

/-- 理由ごとの結果の語は、上の表と一致する。 -/
theorem Reason.outcome_spec (r : Reason) : Reason.outcome r ⦃ x => x = OutcomeOf r ⦄ := by
  unfold Reason.outcome
  cases r <;> simp [OutcomeOf]

theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

theorem to_slice_length (a : Array Std.U8 20#usize) : (Array.to_slice a).length = 20 := by
  simp [Array.to_slice, Slice.length]

/-- `same` の 20 バイトを比べるループは panic しない。`index` より前が等しいなら、`true` を返すことと、
2つの id が等しいことは同値。 -/
theorem CommitId.same_loop_spec (a b : Array Std.U8 20#usize) (index : Std.Usize) (h : index.val ≤ 20)
    (hpre : a.val.take index.val = b.val.take index.val) :
    CommitId.same_loop a b index ⦃ r => r = true ↔ a = b ⦄ := by
  unfold CommitId.same_loop
  apply loop.spec_decr_nat (fun (p : CommitId × CommitId × Std.Usize) => 20 - p.2.2.val)
    (fun p => p.1 = a ∧ p.2.1 = b ∧ p.2.2.val ≤ 20 ∧ a.val.take p.2.2.val = b.val.take p.2.2.val)
  · rintro ⟨a', b', i⟩ ⟨ha, hb, hi, hipre⟩
    simp only at ha hb hi hipre
    subst ha hb
    have ha20 : a'.val.length = 20 := by simp
    have hb20 : b'.val.length = 20 := by simp
    have hlen := to_slice_length a'
    unfold CommitId.same_loop.body
    simp only [lift, bind_ok]
    split
    · rename_i hlt
      have hlt' : i.val < 20 := by scalar_tac
      step as ⟨ x, hx ⟩
      step as ⟨ y, hy ⟩
      split
      · rename_i hxy
        simp only [WP.spec_ok, reduceCtorEq, false_iff]
        intro hab
        subst hab
        have heq : x = y := hx.trans hy.symm
        rw [heq] at hxy
        simp at hxy
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi' ⟩
        have hti : a'.val.take i'.val = b'.val.take i'.val := by
          rw [hi', take_succ_of_lt _ _ (by scalar_tac), take_succ_of_lt _ _ (by scalar_tac), hipre, ← hx, ← hy,
            hxy']
        have hi'20 : i'.val ≤ 20 := by scalar_tac
        have hdec : 20 - i'.val < 20 - i.val := by scalar_tac
        exact ⟨hi'20, hti, hdec⟩
    · rename_i hge
      have hi20 : i.val = 20 := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      apply Aeneas.Std.Array.ext
      have e := hipre
      rw [hi20, List.take_of_length_le (le_of_eq ha20), List.take_of_length_le (le_of_eq hb20)] at e
      exact e
  · exact ⟨rfl, rfl, h, hpre⟩

/-- `same` は panic せず、2つの id が等しいときだけ `true` を返す。 -/
@[step]
theorem CommitId.same_spec (a b : CommitId) : CommitId.same a b ⦃ r => r = true ↔ a = b ⦄ := by
  unfold CommitId.same
  exact CommitId.same_loop_spec a b 0#usize (by simp) (by simp)

/-- bucket を要約するループは panic しない。`index` より前に pending が無く、`failed` がそこまでに pass でない
ものがあったことを表すなら、結果は要約と一致する。 -/
theorem CheckState.of_loop_spec (bs : Slice Bucket) (failed : Bool) (index : Std.Usize)
    (hne : bs.val ≠ []) (h : index.val ≤ bs.length)
    (hpre : Bucket.Pending ∉ bs.val.take index.val)
    (hfailed : failed = true ↔ ∃ b ∈ bs.val.take index.val, b ≠ Bucket.Pass) :
    CheckState.of_loop bs failed index ⦃ c => c = Summary bs.val ⦄ := by
  unfold CheckState.of_loop
  apply loop.spec_decr_nat (fun (p : Bool × Std.Usize) => bs.length - p.2.val)
    (fun p => p.2.val ≤ bs.length ∧ Bucket.Pending ∉ bs.val.take p.2.val ∧
      (p.1 = true ↔ ∃ b ∈ bs.val.take p.2.val, b ≠ Bucket.Pass))
  · rintro ⟨f, i⟩ ⟨hi, hipre, hif⟩
    simp only at hi hipre hif
    unfold CheckState.of_loop.body
    dsimp only
    split
    · rename_i hlt
      have hlt' : i.val < bs.val.length := by scalar_tac
      step as ⟨ x, hx ⟩
      split
      · -- pass
        step as ⟨ i', hi' ⟩
        have ht : bs.val.take i'.val = bs.val.take i.val ++ [Bucket.Pass] := by
          rw [hi', take_succ_of_lt _ _ hlt']
          rw [← hx]
        have h1 : i'.val ≤ bs.length := by scalar_tac
        have h2 : Bucket.Pending ∉ bs.val.take i'.val := by
          rw [ht]
          simp [hipre]
        have h3 : f = true ↔ ∃ b ∈ bs.val.take i'.val, b ≠ Bucket.Pass := by
          rw [ht, hif]
          simp
        have hdec : bs.length - i'.val < bs.length - i.val := by scalar_tac
        exact ⟨h1, h2, h3, hdec⟩
      · -- pending
        have hp : Bucket.Pending ∈ bs.val := by
          have hpi : bs.val[i.val] = Bucket.Pending := by
            rw [← hx]
          exact hpi ▸ List.getElem_mem hlt'
        simp [WP.spec_ok, Summary, hp]
      · -- other
        step as ⟨ i', hi' ⟩
        have ht : bs.val.take i'.val = bs.val.take i.val ++ [Bucket.Other] := by
          rw [hi', take_succ_of_lt _ _ hlt']
          rw [← hx]
        have h1 : i'.val ≤ bs.length := by scalar_tac
        have h2 : Bucket.Pending ∉ bs.val.take i'.val := by
          rw [ht]
          simp [hipre]
        have h3 : True ↔ ∃ b ∈ bs.val.take i'.val, b ≠ Bucket.Pass := by
          rw [ht]
          simp
        have hdec : bs.length - i'.val < bs.length - i.val := by scalar_tac
        exact ⟨h1, h2, h3, hdec⟩
    · rename_i hge
      have hall : bs.val.take i.val = bs.val := by
        apply List.take_of_length_le
        scalar_tac
      rw [hall] at hipre hif
      split
      · rename_i hf
        obtain ⟨b, hb, hbne⟩ := hif.mp hf
        have hnot : ¬ ∀ x ∈ bs.val, x = Bucket.Pass := fun hall' => hbne (hall' b hb)
        simp [WP.spec_ok, Summary, hne, hipre, hnot]
      · rename_i hf
        have hallp : ∀ x ∈ bs.val, x = Bucket.Pass := by
          intro x hx
          by_contra hxne
          exact hf (hif.mpr ⟨x, hx, hxne⟩)
        simp [WP.spec_ok, Summary, hne, hipre]
        exact hallp
  · exact ⟨h, hpre, hfailed⟩

/-- `CheckState::of` は panic せず、bucket の要約を返す。 -/
theorem CheckState.of_spec (bs : Slice Bucket) : CheckState.of bs ⦃ c => c = Summary bs.val ⦄ := by
  unfold CheckState.of
  step as ⟨ e, he ⟩
  split
  · rename_i hb
    have hnil : bs.val = [] := List.eq_nil_of_length_eq_zero (by simpa [Slice.length] using he.mp hb)
    simp [WP.spec_ok, Summary, hnil]
  · rename_i hb
    have hne : bs.val ≠ [] := by
      intro hnil
      exact hb (he.mpr (by simp [Slice.length, hnil]))
    exact CheckState.of_loop_spec bs false 0#usize hne (by simp) (by simp) (by simp)

/-- `decide` はどの入力でも panic しない。 -/
theorem decide_no_panic (r : Request) (o : Observations) : merge_pr.decide.decide r o ⦃ _ => True ⦄ := by
  unfold merge_pr.decide.decide
  step*

/-- SUCCESS か PARTIAL_SUCCESS を返すのは、マージの前の条件がすべて通ったときだけ。さらに SUCCESS は、
`--dry-run` か、マージを確かめたときだけ。

Quint: `models/tooling/merge_pr.qnt` の `successNeedsEveryCheck` と `successNeedsMergeOrDryRun` -/
theorem decide_success_spec (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ reason, s = .Finish reason →
      (OutcomeOf reason = .Success ∨ OutcomeOf reason = .PartialSuccess → ∃ h, PassesBeforeMerge r o h) ∧
      (OutcomeOf reason = .Success → r.dry_run = true ∨ MergeConfirmed o) ⦄ := by
  unfold merge_pr.decide.decide merge_pr.decide.MAX_REVIEW_THREADS
  step* <;> simp [*, OutcomeOf, PassesBeforeMerge, MergeConfirmed] <;>
    refine ⟨by scalar_tac, by scalar_tac, by scalar_tac⟩

/-- マージ（キューへの投入、`--auto`、通常のマージ）を求めるのは、マージの前の条件がすべて通り、`--dry-run` で
ないときだけ。固定する HEAD は、読んだ PR の HEAD と等しい。 -/
theorem decide_merge_spec (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ h,
      (s = .Observe (.Enqueue h) ∨ s = .Observe (.AutoMerge h) ∨ s = .Observe (.PlainMerge h)) →
      PassesBeforeMerge r o h ∧ r.dry_run = false ⦄ := by
  unfold merge_pr.decide.decide merge_pr.decide.MAX_REVIEW_THREADS
  step* <;> simp [*, PassesBeforeMerge] <;>
    refine ⟨by scalar_tac, by scalar_tac, by scalar_tac⟩

/-- マージかキューへの投入を求めるとき、固定する HEAD は、読んだ PR の HEAD そのもの。

Quint: `models/tooling/merge_pr.qnt` の `pinnedHeadIsReadHead` -/
theorem decide_merge_head_spec (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ h,
      (s = .Observe (.Enqueue h) ∨ s = .Observe (.AutoMerge h) ∨ s = .Observe (.PlainMerge h)) →
      o.pull_request = some (.Open h) ⦄ :=
  WP.spec_mono (decide_merge_spec r o) (fun _ hs h hm => (hs h hm).1.1)

/-- 未解決のスレッドが1件でもあれば、マージもキューへの投入も求めず、SUCCESS も PARTIAL_SUCCESS も返さない。

Quint: `models/tooling/merge_pr.qnt` の `unresolvedThreadNeverMerges` -/
theorem decide_unresolved_spec (r : Request) (o : Observations) (t : ReviewThreads)
    (ht : o.review_threads = some t) (hu : 0 < t.unresolved.val) :
    merge_pr.decide.decide r o ⦃ s =>
      (∀ h, s ≠ .Observe (.Enqueue h) ∧ s ≠ .Observe (.AutoMerge h) ∧ s ≠ .Observe (.PlainMerge h)) ∧
      ∀ reason, s = .Finish reason → OutcomeOf reason ≠ .Success ∧ OutcomeOf reason ≠ .PartialSuccess ⦄ := by
  have hno : ∀ h, ¬ PassesBeforeMerge r o h := by
    rintro h ⟨_, _, _, ⟨t', ht', _, hu'⟩, _, _⟩
    rw [ht] at ht'
    cases ht'
    rw [hu'] at hu
    exact Nat.lt_irrefl 0 hu
  apply WP.spec_mono (WP.spec_and (decide_success_spec r o) (decide_merge_spec r o))
  rintro s ⟨hs, hm⟩
  refine ⟨fun h => ⟨fun he => hno h (hm h (Or.inl he)).1, fun he => hno h (hm h (Or.inr (Or.inl he))).1,
    fun he => hno h (hm h (Or.inr (Or.inr he))).1⟩, ?_⟩
  intro reason he
  exact ⟨fun hS => let ⟨h, hp⟩ := (hs reason he).1 (Or.inl hS); hno h hp,
    fun hP => let ⟨h, hp⟩ := (hs reason he).1 (Or.inr hP); hno h hp⟩

/-- PR が OPEN で HEAD の確認を通り、必須のチェックのどれかが終わっておらず、失敗したチェックが無いなら、
結果は RETRY（FAIL でも SUCCESS でもない）。 -/
theorem decide_not_finished_spec (r : Request) (o : Observations) (h : CommitId) (c : RequiredChecks)
    (hpr : o.pull_request = some (.Open h)) (hhead : r.number_given = false → o.local_head = some h)
    (hc : o.required_checks = some c)
    (hnf : c.ci_gate = .NotFinished ∨ c.unresolved_comments = .NotFinished)
    (hg : c.ci_gate ≠ .Failed) (hu : c.unresolved_comments ≠ .Failed) :
    merge_pr.decide.decide r o ⦃ s => ∃ reason, s = .Finish reason ∧ OutcomeOf reason = .Retry ⦄ := by
  rcases c with ⟨g, u⟩
  simp only at hnf hg hu
  unfold merge_pr.decide.decide
  cases g <;> cases u <;> step* <;> simp [*, OutcomeOf]

/-- PR が OPEN で HEAD の確認を通り、Fraktory CI Gate が終わっていなければ、Check unresolved comments に
関係なく、Gate が終わっていないことを理由に RETRY を返す。 -/
theorem decide_ci_gate_not_finished_spec (r : Request) (o : Observations) (h : CommitId) (c : RequiredChecks)
    (hpr : o.pull_request = some (.Open h)) (hhead : r.number_given = false → o.local_head = some h)
    (hc : o.required_checks = some c) (hg : c.ci_gate = .NotFinished) :
    merge_pr.decide.decide r o ⦃ s => s = .Finish (.CheckNotFinished .CiGate) ⦄ := by
  rcases c with ⟨g, u⟩
  simp only at hg
  subst hg
  unfold merge_pr.decide.decide
  step*

/-- 求めるのは、まだ観測していないものだけ。呼び出し側は観測を1つずつ埋めるので、ループは観測の種類の数
（10）以内で止まる。

Quint: `models/tooling/merge_pr.qnt` の `observationLoopStops` -/
theorem decide_observe_spec (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ n, s = .Observe n → NotObserved o n ⦄ := by
  unfold merge_pr.decide.decide
  step* <;> simp [*, NotObserved]

/-- base にマージキューが無いと読めたときだけ、`gh pr merge`（`--auto` か通常のマージ）を求める。キューのある
base では `gh pr merge` は自動マージを頼み、GitHub が PR をマージできないと見ると、自動マージが付いたまま
キューに入らずに残るため（#65）。

Quint: `models/tooling/merge_pr.qnt` の `mergeQueueNeverAutoMerges` -/
theorem decide_merge_queue_never_auto_merges (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ h, (s = .Observe (.AutoMerge h) ∨ s = .Observe (.PlainMerge h)) →
      o.merge_queue = some .NotRequired ⦄ := by
  -- 筋: `AutoMerge` と `PlainMerge` を求める枝は、`merge_queue` の `match` で `NotRequired` に入った後にしかない。
  -- その枝では、場合分けの仮定がそのまま結論になる。ほかの枝は、求めるものの構成子が違うので前提が偽になる。
  unfold merge_pr.decide.decide
  step* <;> simp [*]

/-- マージの前の条件を通り、マージの最後の観測が PR はマージキューにあると言うなら、PARTIAL_SUCCESS を返す
（#65）。

Quint: `models/tooling/merge_pr.qnt` の `queuedIsPartialSuccess` -/
theorem decide_queued_is_partial_success (r : Request) (o : Observations) (hq : QueuedAfterEveryCheck r o) :
    merge_pr.decide.decide r o ⦃ s => ∃ reason, s = .Finish reason ∧ OutcomeOf reason = .PartialSuccess ⦄ := by
  -- 筋: 前提はマージの前の観測をすべて決め、キューの観測もキューにあると言う。キューの観測の4通りで先に場合分け
  -- すると、`decide` の枝のうち前提と矛盾しない枝は、キューにあることを理由に終わる枝だけになり、その理由の語は
  -- PARTIAL_SUCCESS である。
  obtain ⟨hdry, ⟨h, hpr, hhead, ⟨c, hc, hcg, hcu⟩, ⟨t, ht, htt, htu⟩, hre, ⟨n, hac, hn⟩⟩, hqueue⟩ := hq
  unfold merge_pr.decide.decide merge_pr.decide.MAX_REVIEW_THREADS
  rcases hqueue with hmq | ⟨hmq, heq⟩ | ⟨hmq, e, ham⟩ | ⟨hmq, ham, hpm⟩ <;>
    step* <;> simp [OutcomeOf]

/-- 再評価の実行を1回読んだ後の判断。完了を読めば、期限に関係なくその結論で終わる。404 以外の失敗で読めなければ、
待たずに RunUnreadable（FAIL）で終わる。読み直すのは、404 か終わっていない実行の、期限の前だけである。期限で 404
なら RunUnreadable、終わっていなければ TimedOut（RETRY）にする（#61）。

Quint: `models/tooling/merge_pr.qnt` の `completedIsUsed`、`unreadableOnlyAtDeadline`、
`readAgainOnlyForNotFoundOrInProgress` -/
theorem RunWait.after_spec (read : RunRead) (elapsed timeout : Std.U64) :
    RunWait.after read elapsed timeout ⦃ w =>
      (∀ c b, read = .Completed c b → w = .Finish (.Completed c b)) ∧
      (w = .ReadAgain → (read = .NotFound ∨ read = .InProgress) ∧ elapsed.val < timeout.val) ∧
      (w = .Finish .RunUnreadable → read = .Unreadable ∨ (read = .NotFound ∧ timeout.val ≤ elapsed.val)) ∧
      (w = .Finish .TimedOut → read = .InProgress ∧ timeout.val ≤ elapsed.val) ⦄ := by
  -- 筋: 読み取りの4通りで場合分けし、404 と終わっていない実行では、さらに期限との比較で場合分けする。どの枝も
  -- 返す値が決まるので、4つの主張は構成子の比較と、期限の比較の仮定から出る。
  unfold RunWait.after
  cases read <;> simp only [] <;> (try split) <;> simp [WP.spec_ok] <;> scalar_tac

/-- 再評価の待ちは止まる。呼び出し側が k 番目（0 から）の読み取りを dispatch から `k * poll` 秒以上の後に行うなら、
`timeout / poll + 1` 番目の読み取りでは、何を読んでも読み直さない。読み取りは `timeout / poll + 2` 回以内で
終わる。時計が進むことは呼び出し側（xtask）が `Instant` で守り、ここでは証明しない。

Quint: `models/tooling/merge_pr.qnt` の `waitStops` -/
theorem RunWait.wait_stops (read : RunRead) (elapsed timeout : Std.U64) (poll : Nat) (hpoll : 0 < poll)
    (helapsed : (timeout.val / poll + 1) * poll ≤ elapsed.val) :
    RunWait.after read elapsed timeout ⦃ w => w ≠ .ReadAgain ⦄ := by
  have hlt : timeout.val < (timeout.val / poll + 1) * poll := by
    rw [Nat.mul_comm]
    exact Nat.lt_mul_div_succ timeout.val hpoll
  apply WP.spec_mono (RunWait.after_spec read elapsed timeout)
  rintro w ⟨_, hagain, _, _⟩ hw
  exact Nat.lt_asymm (Nat.lt_of_lt_of_le hlt helapsed) (hagain hw).2

/-! ### `GH_REPO` の読み取り（`RepositorySource::of`、#68） -/

open merge_pr.repository_source merge_pr.repository_malformation merge_pr.segment

/-- セグメントに置ける ASCII バイト（`A`〜`Z`、`a`〜`z`、`0`〜`9`、`-`、`_`、`.`）。Rust の関数を参照せずに書く。 -/
def AllowedSegmentByte (b : Std.U8) : Prop :=
  (65 ≤ b.val ∧ b.val ≤ 90) ∨ (97 ≤ b.val ∧ b.val ≤ 122) ∨ (48 ≤ b.val ∧ b.val ≤ 57) ∨
  b.val = 45 ∨ b.val = 95 ∨ b.val = 46

/-- 入力バイト列からセグメントが切り出す部分列。 -/
def SegmentBytes (value : List Std.U8) (s : Segment) : List Std.U8 :=
  (value.drop s.start.val).take (s.end.val - s.start.val)

/-- セグメントの範囲が入力バイト列の中に収まり、空でない。 -/
def InBoundsNonEmpty (value : List Std.U8) (s : Segment) : Prop :=
  s.start.val < s.end.val ∧ s.end.val ≤ value.length

/-- セグメントが入力バイト列の中の空でない範囲であり、許可された文字だけからなり、`.` と `..` ではない。 -/
def ValidSegment (value : List Std.U8) (s : Segment) : Prop :=
  InBoundsNonEmpty value s ∧
  (∀ j (hj : j < value.length), s.start.val ≤ j → j < s.end.val → AllowedSegmentByte value[j]) ∧
  SegmentBytes value s ≠ [46#u8] ∧
  SegmentBytes value s ≠ [46#u8, 46#u8]

/-- ASCII 大文字（`A`〜`Z`）を小文字（`a`〜`z`）にそろえたバイト値。 -/
def AsciiLowerNat (b : Std.U8) : Nat :=
  if 65 ≤ b.val ∧ b.val ≤ 90 then b.val + 32 else b.val

/-- バイト列を ASCII 小文字にそろえた値列。 -/
def LowerBytes (l : List Std.U8) : List Nat :=
  l.map AsciiLowerNat

/-- `github.com` の 10 バイト（ASCII 小文字）。Rust の定数を参照せずに書く。 -/
def GithubComBytes : List Std.U8 :=
  [103#u8, 105#u8, 116#u8, 104#u8, 117#u8, 98#u8, 46#u8, 99#u8, 111#u8, 109#u8]

/-- `github.com` の 10 バイトの数値列。 -/
def GithubComNats : List Nat :=
  [103, 105, 116, 104, 117, 98, 46, 99, 111, 109]

/-- ホストが `github.com` であるか、末尾が `.github.com` である（ASCII の大文字小文字を区別しない。空のラベルの
`.github.com` も含む）。 -/
def IsGithubComHost (host : List Std.U8) : Prop :=
  LowerBytes host = GithubComNats ∨
  ∃ prefix_bytes : List Nat, LowerBytes host = prefix_bytes ++ [46] ++ GithubComNats

theorem github_com_bytes : GITHUB_COM.val = GithubComBytes := by
  unfold GITHUB_COM GithubComBytes
  rfl

theorem segment_bytes_length (value : List Std.U8) (s : Segment) (hle : s.end.val ≤ value.length) :
    (SegmentBytes value s).length = s.end.val - s.start.val := by
  unfold SegmentBytes
  rw [List.length_take, List.length_drop]
  exact Nat.min_eq_left (Nat.sub_le_sub_right hle s.start.val)

theorem segment_bytes_getElem (value : List Std.U8) (s : Segment) (k : Nat)
    (hk : k < s.end.val - s.start.val) (hle : s.end.val ≤ value.length) :
    (SegmentBytes value s)[k]'(by rw [segment_bytes_length value s hle]; exact hk) =
      value[s.start.val + k]'(Nat.lt_of_lt_of_le (Nat.add_lt_of_lt_sub' hk) hle) := by
  unfold SegmentBytes
  rw [List.getElem_take, List.getElem_drop]

theorem segment_bytes_eq_one_iff (value : List Std.U8) (s : Segment) (b : Std.U8)
    (hb : InBoundsNonEmpty value s) :
    SegmentBytes value s = [b] ↔
      s.end.val - s.start.val = 1 ∧ value[s.start.val]'(Nat.lt_of_lt_of_le hb.1 hb.2) = b := by
  constructor
  · intro heq
    have hlen : (SegmentBytes value s).length = 1 := by rw [heq]; rfl
    rw [segment_bytes_length value s hb.2] at hlen
    have h0 := congrArg (fun l => l[0]?) heq
    have hlt : 0 < (SegmentBytes value s).length := by
      rw [segment_bytes_length value s hb.2, hlen]
      exact Nat.zero_lt_one
    rw [List.getElem?_eq_getElem hlt] at h0
    simp only [List.getElem?_cons_zero, Option.some.injEq] at h0
    have hg := segment_bytes_getElem value s 0 (by rw [hlen]; exact Nat.zero_lt_one) hb.2
    simp only [Nat.add_zero] at hg
    rw [hg] at h0
    exact ⟨hlen, h0⟩
  · rintro ⟨hlen, h0⟩
    apply List.ext_getElem
    · rw [segment_bytes_length value s hb.2, hlen]
      rfl
    · intro k hk1 hk2
      have hk0 : k = 0 := Nat.lt_one_iff.mp (by simpa using hk2)
      subst hk0
      rw [segment_bytes_getElem value s 0 (by rw [hlen]; exact Nat.zero_lt_one) hb.2]
      simpa using h0

theorem segment_bytes_eq_two_iff (value : List Std.U8) (s : Segment) (b0 b1 : Std.U8)
    (hb : InBoundsNonEmpty value s) :
    SegmentBytes value s = [b0, b1] ↔
      s.end.val - s.start.val = 2 ∧
      value[s.start.val]'(Nat.lt_of_lt_of_le hb.1 hb.2) = b0 ∧
      ∃ (h1 : s.start.val + 1 < value.length), value[s.start.val + 1]'h1 = b1 := by
  constructor
  · intro heq
    have hlen : (SegmentBytes value s).length = 2 := by rw [heq]; rfl
    rw [segment_bytes_length value s hb.2] at hlen
    have h0 := congrArg (fun l => l[0]?) heq
    have h1 := congrArg (fun l => l[1]?) heq
    have hlt0 : 0 < (SegmentBytes value s).length := by
      rw [segment_bytes_length value s hb.2, hlen]
      decide
    have hlt1 : 1 < (SegmentBytes value s).length := by
      rw [segment_bytes_length value s hb.2, hlen]
      decide
    rw [List.getElem?_eq_getElem hlt0] at h0
    rw [List.getElem?_eq_getElem hlt1] at h1
    simp only [List.getElem?_cons_zero, List.getElem?_cons_succ, Option.some.injEq] at h0 h1
    have hg0 := segment_bytes_getElem value s 0 (by rw [hlen]; decide) hb.2
    have hg1 := segment_bytes_getElem value s 1 (by rw [hlen]; decide) hb.2
    simp only [Nat.add_zero] at hg0
    rw [hg0] at h0
    rw [hg1] at h1
    refine ⟨hlen, h0, ?_, h1⟩
    have hlt_end : s.start.val + 1 < s.end.val := by scalar_tac
    exact Nat.lt_of_lt_of_le hlt_end hb.2
  · rintro ⟨hlen, h0, h1lt, h1⟩
    apply List.ext_getElem
    · rw [segment_bytes_length value s hb.2, hlen]
      rfl
    · intro k hk1 hk2
      have hk2' : k < 2 := by simpa using hk2
      match k with
      | 0 =>
        rw [segment_bytes_getElem value s 0 (by rw [hlen]; decide) hb.2]
        simpa using h0
      | 1 =>
        rw [segment_bytes_getElem value s 1 (by rw [hlen]; decide) hb.2]
        simpa using h1
      | n + 2 =>
        exact False.elim (Nat.not_lt_of_ge (Nat.le_add_left 2 n) hk2')

/-- `is_allowed_byte` は panic せず、許可された文字のときだけ `true` を返す。 -/
@[step]
theorem is_allowed_byte_spec (b : Std.U8) :
    is_allowed_byte b ⦃ r => r = true ↔ AllowedSegmentByte b ⦄ := by
  -- 筋: 範囲の if と定数 45, 95, 46 の match をすべて展開すると、どの枝も定数の真偽値を返す。
  -- 各枝の比較条件から `AllowedSegmentByte` との同値が従う。
  unfold is_allowed_byte AllowedSegmentByte
  split_ifs <;> (try split) <;>
    simp only [WP.spec_ok, true_iff, false_iff, Bool.false_eq_true] <;>
    first
    | decide
    | scalar_tac
    | (rintro (⟨_, _⟩ | ⟨_, _⟩ | ⟨_, _⟩ | h | h | h) <;>
        first
        | scalar_tac
        | exact ‹b = 45#u8 → False› (UScalar.eq_of_val_eq h)
        | exact ‹b = 95#u8 → False› (UScalar.eq_of_val_eq h)
        | exact ‹b = 46#u8 → False› (UScalar.eq_of_val_eq h))

/-- `all_allowed_bytes` のループは panic せず、`start` から `stop` の手前までがすべて許可された文字のときだけ
`true` を返す。 -/
theorem all_allowed_bytes_loop_spec (value : Slice Std.U8) (stop index : Std.Usize) (start : Nat)
    (hle : stop.val ≤ value.length) (hsi : start ≤ index.val) (hi : index.val ≤ stop.val)
    (hpre : ∀ j (hj : j < value.length), start ≤ j → j < index.val → AllowedSegmentByte value.val[j]) :
    all_allowed_bytes_loop value stop index ⦃ r =>
      r = true ↔ ∀ j (hj : j < value.length), start ≤ j → j < stop.val → AllowedSegmentByte value.val[j] ⦄ := by
  -- 筋: 残りの要素数 `stop - index` を減らす不変条件「`start ≤ index ≤ stop` かつ `start..index` がすべて許可文字」で
  -- ループを進め、許可外の文字を見つけた時点で `false`、最後まで進めば `true` を返す。
  unfold all_allowed_bytes_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => stop.val - i.val)
    (fun i => start ≤ i.val ∧ i.val ≤ stop.val ∧
      ∀ j (hj : j < value.length), start ≤ j → j < i.val → AllowedSegmentByte value.val[j])
  · rintro i ⟨hsi', hi', hipre⟩
    unfold all_allowed_bytes_loop.body
    split
    · rename_i hlt
      have hlt_len : i.val < value.length := by scalar_tac
      step as ⟨ b, hb ⟩
      step as ⟨ okb, hokb ⟩
      split
      · rename_i htrue
        have hall_b : AllowedSegmentByte value.val[i.val] := by
          rw [← hb]
          exact hokb.mp htrue
        step as ⟨ i', hi'' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hsj hji
        by_cases hjlt : j < i.val
        · exact hipre j hj hsj hjlt
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          exact hall_b
      · rename_i hfalse
        have hnot_b : ¬ AllowedSegmentByte value.val[i.val] := by
          intro hall_b
          rw [← hb] at hall_b
          exact hfalse (hokb.mpr hall_b)
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro hall
        exact hnot_b (hall i.val hlt_len hsi' (by scalar_tac))
    · rename_i hge
      simp only [WP.spec_ok, true_iff]
      intro j hj hsj hjstop
      exact hipre j hj hsj (by scalar_tac)
  · exact ⟨hsi, hi, hpre⟩

/-- `all_allowed_bytes` は panic せず、セグメント内のすべてのバイトが許可された文字のときだけ `true` を返す。 -/
@[step]
theorem all_allowed_bytes_spec (value : Slice Std.U8) (segment : Segment)
    (hs : segment.start.val ≤ segment.end.val) (he : segment.end.val ≤ value.length) :
    all_allowed_bytes value segment ⦃ r =>
      r = true ↔
        ∀ j (hj : j < value.length), segment.start.val ≤ j → j < segment.end.val →
          AllowedSegmentByte value.val[j] ⦄ := by
  unfold all_allowed_bytes
  exact all_allowed_bytes_loop_spec value segment.«end» segment.start segment.start.val he
    (Nat.le_refl _) hs (fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2))

/-- `is_valid` は空でない範囲のセグメントで panic せず、許可された文字だけからなり `.` と `..` でないときだけ
`true` を返す。 -/
@[step]
theorem is_valid_spec (value : Slice Std.U8) (segment : Segment) (hb : InBoundsNonEmpty value.val segment) :
    is_valid value segment ⦃ r => r = true ↔ ValidSegment value.val segment ⦄ := by
  -- 筋: 先頭が `.` で長さが 1 または長さ 2 で 2 文字目も `.` なら `false` を返し、`SegmentBytes` が `.` か `..`
  -- であることから `¬ ValidSegment` を得る。それ以外は `.` でも `..` でもないので、`all_allowed_bytes` の結果が
  -- そのまま `ValidSegment` と同値になる。
  unfold is_valid
  have hlt_start : segment.start.val < value.length := Nat.lt_of_lt_of_le hb.1 hb.2
  have hle_se : segment.start.val ≤ segment.end.val := Nat.le_of_lt hb.1
  have hle_ev : segment.end.val ≤ value.length := hb.2
  step as ⟨ length, hlen ⟩
  step as ⟨ b0, hb0 ⟩
  split
  · rename_i hb0_dot
    split
    · rename_i hlen1
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro hval
      apply hval.2.2.1
      rw [segment_bytes_eq_one_iff value.val segment 46#u8 hb]
      refine ⟨by scalar_tac, ?_⟩
      rw [← hb0]
      exact hb0_dot
    · rename_i hlen_ne1
      split
      · rename_i hlen2
        have hlt_next : segment.start.val + 1 < value.length := by scalar_tac
        step as ⟨ i1, hi1 ⟩
        step as ⟨ b1, hb1 ⟩
        split
        · rename_i hb1_dot
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro hval
          apply hval.2.2.2
          rw [segment_bytes_eq_two_iff value.val segment 46#u8 46#u8 hb]
          refine ⟨by scalar_tac, ?_, hlt_next, ?_⟩
          · rw [← hb0]; exact hb0_dot
          · simpa [hi1] using hb1.symm.trans hb1_dot
        · rename_i hb1_ne_dot
          apply WP.spec_mono (all_allowed_bytes_spec value segment hle_se hle_ev)
          intro r hr
          rw [hr]
          unfold ValidSegment
          constructor
          · intro hall
            refine ⟨hb, hall, ?_, ?_⟩
            · intro heq
              rw [segment_bytes_eq_one_iff value.val segment 46#u8 hb] at heq
              exact hlen_ne1 (UScalar.eq_of_val_eq (by scalar_tac))
            · intro heq
              rw [segment_bytes_eq_two_iff value.val segment 46#u8 46#u8 hb] at heq
              obtain ⟨_, _, _, h1dot⟩ := heq
              apply hb1_ne_dot
              have hb1' : value.val[segment.start.val + 1]'hlt_next = b1 := by
                simpa [hi1] using hb1.symm
              rw [← hb1']
              exact h1dot
          · rintro ⟨_, hall, _, _⟩
            exact hall
      · rename_i hlen_ne2
        apply WP.spec_mono (all_allowed_bytes_spec value segment hle_se hle_ev)
        intro r hr
        rw [hr]
        unfold ValidSegment
        constructor
        · intro hall
          refine ⟨hb, hall, ?_, ?_⟩
          · intro heq
            rw [segment_bytes_eq_one_iff value.val segment 46#u8 hb] at heq
            exact hlen_ne1 (UScalar.eq_of_val_eq (by scalar_tac))
          · intro heq
            rw [segment_bytes_eq_two_iff value.val segment 46#u8 46#u8 hb] at heq
            exact hlen_ne2 (UScalar.eq_of_val_eq (by scalar_tac))
        · rintro ⟨_, hall, _, _⟩
          exact hall
  · rename_i hb0_ne_dot
    apply WP.spec_mono (all_allowed_bytes_spec value segment hle_se hle_ev)
    intro r hr
    rw [hr]
    unfold ValidSegment
    constructor
    · intro hall
      refine ⟨hb, hall, ?_, ?_⟩
      · intro heq
        rw [segment_bytes_eq_one_iff value.val segment 46#u8 hb] at heq
        obtain ⟨_, h0dot⟩ := heq
        rw [← hb0] at h0dot
        exact hb0_ne_dot h0dot
      · intro heq
        rw [segment_bytes_eq_two_iff value.val segment 46#u8 46#u8 hb] at heq
        obtain ⟨_, h0dot, _, _⟩ := heq
        rw [← hb0] at h0dot
        exact hb0_ne_dot h0dot
    · rintro ⟨_, hall, _, _⟩
      exact hall

/-- `find_slash` は `start ≤ value.length` で panic せず、`start` 以降の最初の `/` の位置（無ければ長さ）を返す。 -/
@[step]
theorem find_slash_spec (value : Slice Std.U8) (start : Std.Usize) (h : start.val ≤ value.length) :
    find_slash value start ⦃ r =>
      start.val ≤ r.val ∧ r.val ≤ value.length ∧
      (∀ j (hj : j < value.length), start.val ≤ j → j < r.val → value.val[j] ≠ 47#u8) ∧
      (∀ (hr : r.val < value.length), value.val[r.val]'hr = 47#u8) ⦄ := by
  -- 筋: 残りのバイト数 `length - index` を減らしながら、`start..index` に `/` が無いことを保つ。
  -- `/` を見つけたらその位置を、末尾まで達したら長さを返す。
  unfold find_slash find_slash_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => value.length - i.val)
    (fun i => start.val ≤ i.val ∧ i.val ≤ value.length ∧
      ∀ j (hj : j < value.length), start.val ≤ j → j < i.val → value.val[j] ≠ 47#u8)
  · rintro i ⟨hsi, hi, hipre⟩
    unfold find_slash_loop.body
    dsimp only
    split
    · rename_i hlt
      have hlt_len : i.val < value.length := by scalar_tac
      step as ⟨ b, hb ⟩
      split
      · rename_i hslash
        simp only [WP.spec_ok]
        refine ⟨hsi, hi, hipre, fun _ => ?_⟩
        rw [← hb]
        exact hslash
      · rename_i hne_slash
        step as ⟨ i', hi' ⟩
        refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hsj hji
        by_cases hjlt : j < i.val
        · exact hipre j hj hsj hjlt
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          rw [← hb]
          exact hne_slash
    · rename_i hge
      simp only [WP.spec_ok]
      have hieq : i.val = value.length := by scalar_tac
      refine ⟨by scalar_tac, by scalar_tac, ?_, fun hlt => False.elim (Nat.lt_irrefl value.length (by scalar_tac))⟩
      intro j hj hsj _
      exact hipre j hj hsj (by scalar_tac)
  · exact ⟨Nat.le_refl _, h, fun _ _ h1 h2 => False.elim (Nat.not_lt_of_ge h1 h2)⟩

/-- `holds_ascii_lower_at` のループは panic せず、ASCII 大文字を小文字にそろえて `lower_pattern` と一致するときだけ
`true` を返す。 -/
theorem holds_ascii_lower_at_loop_spec (value : Slice Std.U8) (at_ : Std.Usize) (lower_pattern : Slice Std.U8)
    (index : Std.Usize) (hfit : at_.val + lower_pattern.length ≤ value.length)
    (hi : index.val ≤ lower_pattern.length)
    (hpre : ∀ j (hj : j < lower_pattern.length), j < index.val →
      AsciiLowerNat (value.val[at_.val + j]'(by scalar_tac)) = lower_pattern.val[j].val) :
    holds_ascii_lower_at_loop value at_ lower_pattern index ⦃ r =>
      r = true ↔
        ∀ j (hj : j < lower_pattern.length),
          AsciiLowerNat (value.val[at_.val + j]'(by scalar_tac)) = lower_pattern.val[j].val ⦄ := by
  -- 筋: 残り長 `lower_pattern.length - index` を減らしつつ、`index` より前が小文字化後に一致することを保つ。
  unfold holds_ascii_lower_at_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => lower_pattern.length - i.val)
    (fun i => i.val ≤ lower_pattern.length ∧
      ∀ j (hj : j < lower_pattern.length), j < i.val →
        AsciiLowerNat (value.val[at_.val + j]'(by scalar_tac)) = lower_pattern.val[j].val)
  · rintro i ⟨hi', hipre⟩
    unfold holds_ascii_lower_at_loop.body
    dsimp only
    split
    · rename_i hlt
      have hlt_pat : i.val < lower_pattern.length := by scalar_tac
      have hlt_val : at_.val + i.val < value.length := by scalar_tac
      step as ⟨ i1, hi1 ⟩
      step as ⟨ byte, hbyte ⟩
      have hlower :
          (if 65#u8 ≤ byte then
            if byte ≤ 90#u8 then do
              let i2 ← 97#u8 - 65#u8
              byte + i2
            else ok byte
          else ok byte) ⦃ lower => lower.val = AsciiLowerNat byte ⦄ := by
        unfold AsciiLowerNat
        split_ifs <;> (try step) <;> (try step) <;> (try simp only [WP.spec_ok]) <;> scalar_tac
      apply WP.spec_bind hlower
      intro lower hlower_val
      step as ⟨ pat, hpat ⟩
      split
      · rename_i hne
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro hall
        have heq := hall i.val hlt_pat
        have hbyte' : value.val[at_.val + i.val]'hlt_val = byte := by
          simpa [hi1] using hbyte.symm
        rw [hbyte', ← hlower_val, ← hpat] at heq
        exact (bne_iff_ne.mp hne) (UScalar.eq_of_val_eq heq)
      · rename_i heq_b
        have hval_eq : AsciiLowerNat (value.val[at_.val + i.val]'hlt_val) = lower_pattern.val[i.val].val := by
          have hbyte' : value.val[at_.val + i.val]'hlt_val = byte := by
            simpa [hi1] using hbyte.symm
          rw [hbyte', ← hlower_val, ← hpat]
          have hbeq : lower = pat := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr heq_b)
          rw [hbeq]
        step as ⟨ i', hi'' ⟩
        refine ⟨by scalar_tac, ?_, by scalar_tac⟩
        intro j hj hji
        by_cases hjlt : j < i.val
        · exact hipre j hj hjlt
        · have hjeq : j = i.val := by scalar_tac
          subst hjeq
          exact hval_eq
    · rename_i hge
      simp only [WP.spec_ok, true_iff]
      intro j hj
      exact hipre j hj (by scalar_tac)
  · exact ⟨hi, hpre⟩

/-- `holds_ascii_lower_at` は収まる範囲で panic せず、ASCII 大文字を小文字にそろえた列が `lower_pattern` と
一致するときだけ `true` を返す。 -/
@[step]
theorem holds_ascii_lower_at_spec (value : Slice Std.U8) (at_ : Std.Usize) (lower_pattern : Slice Std.U8)
    (hfit : at_.val + lower_pattern.length ≤ value.length) :
    holds_ascii_lower_at value at_ lower_pattern ⦃ r =>
      r = true ↔
        ∀ j (hj : j < lower_pattern.length),
          AsciiLowerNat (value.val[at_.val + j]'(by scalar_tac)) = lower_pattern.val[j].val ⦄ := by
  unfold holds_ascii_lower_at
  exact holds_ascii_lower_at_loop_spec value at_ lower_pattern 0#usize hfit (Nat.zero_le _)
    (fun _ _ hlt => False.elim (Nat.not_lt_zero _ hlt))

theorem ascii_lower_nat_eq_46_iff (b : Std.U8) : AsciiLowerNat b = 46 ↔ b = 46#u8 := by
  unfold AsciiLowerNat
  constructor
  · intro h
    split_ifs at h
    · scalar_tac
    · exact UScalar.eq_of_val_eq h
  · intro h
    rw [h]
    rfl

theorem lower_bytes_segment_eq_github_com_iff (value : List Std.U8) (s : Segment)
    (hlen : s.end.val - s.start.val = 10) (hle : s.end.val ≤ value.length) :
    LowerBytes (SegmentBytes value s) = GithubComNats ↔
      ∀ j (hj : j < GITHUB_COM.length),
        AsciiLowerNat (value[s.start.val + j]'(by
          have h10 : GITHUB_COM.length = 10 := by simp [Slice.length, github_com_bytes, GithubComBytes]
          scalar_tac)) = GITHUB_COM.val[j].val := by
  have h10 : GITHUB_COM.length = 10 := by simp [Slice.length, github_com_bytes, GithubComBytes]
  have hgn : GithubComNats = GITHUB_COM.val.map (fun b => b.val) := by
    rw [github_com_bytes]
    rfl
  constructor
  · intro heq j hj
    have hj10 : j < 10 := by scalar_tac
    have hidx := congrArg (fun l => l[j]?) heq
    have hlen_l : (LowerBytes (SegmentBytes value s)).length = 10 := by
      unfold LowerBytes
      rw [List.length_map, segment_bytes_length value s hle, hlen]
    have hlen_r : GithubComNats.length = 10 := rfl
    rw [List.getElem?_eq_getElem (by rw [hlen_l]; exact hj10),
        List.getElem?_eq_getElem (by rw [hlen_r]; exact hj10)] at hidx
    simp only [Option.some.injEq] at hidx
    unfold LowerBytes at hidx
    rw [List.getElem_map, segment_bytes_getElem value s j (by rw [hlen]; exact hj10) hle] at hidx
    rw [hidx]
    simp only [hgn, List.getElem_map]
  · intro hall
    apply List.ext_getElem
    · unfold LowerBytes
      rw [List.length_map, segment_bytes_length value s hle, hlen]
      rfl
    · intro j hj1 hj2
      have hj10 : j < 10 := by simpa [GithubComNats] using hj2
      have hjg : j < GITHUB_COM.length := by scalar_tac
      simp only [LowerBytes, List.getElem_map]
      rw [segment_bytes_getElem value s j (by rw [hlen]; exact hj10) hle]
      rw [hall j hjg]
      simp only [hgn, List.getElem_map]

theorem segment_bytes_split (value : List Std.U8) (s : Segment) (m : Std.Usize)
    (hsm : s.start.val ≤ m.val) (hme : m.val ≤ s.end.val) (hle : s.end.val ≤ value.length) :
    SegmentBytes value s =
      SegmentBytes value { start := s.start, «end» := m } ++
      SegmentBytes value { start := m, «end» := s.«end» } := by
  apply List.ext_getElem
  · rw [List.length_append,
        segment_bytes_length value s hle,
        segment_bytes_length value { start := s.start, «end» := m } (Nat.le_trans hme hle),
        segment_bytes_length value { start := m, «end» := s.«end» } hle]
    scalar_tac
  · intro k hk1 hk2
    have hk_se : k < s.end.val - s.start.val := by
      rw [segment_bytes_length value s hle] at hk1
      exact hk1
    rw [segment_bytes_getElem value s k hk_se hle]
    by_cases hlt : k < m.val - s.start.val
    · have hlt' : k < (SegmentBytes value { start := s.start, «end» := m }).length := by
        rw [segment_bytes_length value { start := s.start, «end» := m } (Nat.le_trans hme hle)]
        exact hlt
      rw [List.getElem_append_left hlt']
      rw [segment_bytes_getElem value { start := s.start, «end» := m } k hlt (Nat.le_trans hme hle)]
    · have hge' : (SegmentBytes value { start := s.start, «end» := m }).length ≤ k := by
        rw [segment_bytes_length value { start := s.start, «end» := m } (Nat.le_trans hme hle)]
        exact Nat.le_of_not_lt hlt
      rw [List.getElem_append_right hge']
      have hlen_l : (SegmentBytes value { start := s.start, «end» := m }).length = m.val - s.start.val :=
        segment_bytes_length value { start := s.start, «end» := m } (Nat.le_trans hme hle)
      have hk_r : k - (SegmentBytes value { start := s.start, «end» := m }).length < s.end.val - m.val := by
        rw [hlen_l]
        scalar_tac
      rw [segment_bytes_getElem value { start := m, «end» := s.«end» } _ hk_r hle]
      congr 1
      rw [hlen_l]
      scalar_tac

/-- `is_github_com` は空でない範囲のホストで panic せず、ホストが `github.com` であるか末尾が `.github.com`
（ASCII の大文字小文字を区別しない。空のラベルの `.github.com` も含む）のときだけ `true` を返す。 -/
@[step]
theorem is_github_com_spec (value : Slice Std.U8) (host : Segment) (hb : InBoundsNonEmpty value.val host) :
    is_github_com value host ⦃ r => r = true ↔ IsGithubComHost (SegmentBytes value.val host) ⦄ := by
  -- 筋: 長さが 10 未満なら `github.com` にも `*.github.com` にもなり得ないので `false`。
  -- 長さがちょうど 10 なら `holds_ascii_lower_at` の結果がそのまま `LowerBytes = GithubComNats` と同値。
  -- 長さが 11 以上なら末尾 10 バイトの手前を `.` と比べ、`.` かつ末尾 10 バイトが小文字化後に `github.com`
  -- のときだけ `true` となり、`IsGithubComHost` と同値になる。
  unfold is_github_com
  have h10 : GITHUB_COM.length = 10 := by simp [Slice.length, github_com_bytes, GithubComBytes]
  have hle_se : host.start.val ≤ host.end.val := Nat.le_of_lt hb.1
  have hle_ev : host.end.val ≤ value.length := hb.2
  step as ⟨ length, hlen ⟩
  split
  · rename_i hlt10
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro (heq | ⟨p, heq⟩)
    · have hlen_eq := congrArg List.length heq
      unfold LowerBytes at hlen_eq
      rw [List.length_map, segment_bytes_length value.val host hle_ev] at hlen_eq
      have hgn_len : GithubComNats.length = 10 := rfl
      rw [hgn_len] at hlen_eq
      scalar_tac
    · have hlen_eq := congrArg List.length heq
      unfold LowerBytes at hlen_eq
      rw [List.length_map, segment_bytes_length value.val host hle_ev,
          List.length_append, List.length_append] at hlen_eq
      have hgn_len : GithubComNats.length = 10 := rfl
      rw [hgn_len] at hlen_eq
      scalar_tac
  · rename_i hge10
    step as ⟨ suffix, hsuffix ⟩
    have hfit : suffix.val + GITHUB_COM.length ≤ value.length := by scalar_tac
    have hhs_le : host.start.val ≤ suffix.val := by scalar_tac
    have hse_le : suffix.val ≤ host.end.val := by scalar_tac
    split
    · rename_i hsuf_gt
      have hi2_lt : suffix.val - 1 < value.length := by scalar_tac
      step as ⟨ i2, hi2 ⟩
      step as ⟨ dot_byte, hdot ⟩
      have hsplit_all :
          LowerBytes (SegmentBytes value.val host) =
            LowerBytes (SegmentBytes value.val { start := host.start, «end» := i2 }) ++
            [AsciiLowerNat dot_byte] ++
            LowerBytes (SegmentBytes value.val { start := suffix, «end» := host.«end» }) := by
        have h1 := segment_bytes_split value.val host suffix hhs_le hse_le hle_ev
        have h2 := segment_bytes_split value.val { start := host.start, «end» := suffix } i2
          (by scalar_tac) (by scalar_tac) (Nat.le_trans hse_le hle_ev)
        have hmid : SegmentBytes value.val { start := i2, «end» := suffix } = [dot_byte] := by
          rw [segment_bytes_eq_one_iff value.val { start := i2, «end» := suffix } dot_byte
                ⟨by scalar_tac, Nat.le_trans hse_le hle_ev⟩]
          exact ⟨by scalar_tac, hdot.symm⟩
        rw [h1, h2, hmid]
        unfold LowerBytes
        rw [List.map_append, List.map_append]
        rfl
      split
      · rename_i hne_dot
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro (heq | ⟨p, heq⟩)
        · have hlen_eq := congrArg List.length heq
          unfold LowerBytes at hlen_eq
          rw [List.length_map, segment_bytes_length value.val host hle_ev] at hlen_eq
          have hgn_len : GithubComNats.length = 10 := rfl
          rw [hgn_len] at hlen_eq
          scalar_tac
        · rw [hsplit_all] at heq
          have hlen_suf : (LowerBytes (SegmentBytes value.val { start := suffix, «end» := host.«end» })).length = 10 := by
            unfold LowerBytes
            rw [List.length_map, segment_bytes_length value.val { start := suffix, «end» := host.«end» } hle_ev]
            scalar_tac
          have hgn_len : GithubComNats.length = 10 := rfl
          have hlen_eq := congrArg List.length heq
          simp only [List.length_append, List.length_singleton, hlen_suf, hgn_len] at hlen_eq
          have hp_len : (LowerBytes (SegmentBytes value.val { start := host.start, «end» := i2 })).length = p.length := by
            scalar_tac
          have hidx := congrArg (fun l => l[p.length]?) heq
          have hlt_l : p.length < (LowerBytes (SegmentBytes value.val { start := host.start, «end» := i2 }) ++ [AsciiLowerNat dot_byte]).length := by
            rw [List.length_append, List.length_singleton, hp_len]
            exact Nat.lt_succ_self _
          have hlt_r : p.length < (p ++ [46]).length := by
            rw [List.length_append, List.length_singleton]
            exact Nat.lt_succ_self _
          rw [List.getElem?_append_left hlt_l, List.getElem?_append_left hlt_r,
              List.getElem?_append_right (Nat.le_of_eq hp_len),
              List.getElem?_append_right (Nat.le_refl p.length)] at hidx
          rw [hp_len, Nat.sub_self] at hidx
          simp only [List.getElem?_cons_zero, Option.some.injEq] at hidx
          exact (bne_iff_ne.mp hne_dot) ((ascii_lower_nat_eq_46_iff dot_byte).mp hidx)
      · rename_i heq_dot
        have hdot_eq : dot_byte = 46#u8 := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr heq_dot)
        apply WP.spec_mono (holds_ascii_lower_at_spec value suffix GITHUB_COM hfit)
        intro r hr
        rw [hr, ← lower_bytes_segment_eq_github_com_iff value.val { start := suffix, «end» := host.«end» }
              (by scalar_tac) hle_ev]
        unfold IsGithubComHost
        rw [hsplit_all, hdot_eq]
        have h46 : AsciiLowerNat 46#u8 = 46 := rfl
        rw [h46]
        constructor
        · intro hsuf_eq
          exact Or.inr ⟨LowerBytes (SegmentBytes value.val { start := host.start, «end» := i2 }),
            by rw [hsuf_eq]⟩
        · rintro (heq | ⟨p, heq⟩)
          · have hlen_eq := congrArg List.length heq
            have hlen_suf : (LowerBytes (SegmentBytes value.val { start := suffix, «end» := host.«end» })).length = 10 := by
              unfold LowerBytes
              rw [List.length_map, segment_bytes_length value.val { start := suffix, «end» := host.«end» } hle_ev]
              scalar_tac
            have hgn_len : GithubComNats.length = 10 := rfl
            simp only [List.length_append, List.length_singleton, hlen_suf, hgn_len] at hlen_eq
            scalar_tac
          · have hlen_suf : (LowerBytes (SegmentBytes value.val { start := suffix, «end» := host.«end» })).length = 10 := by
              unfold LowerBytes
              rw [List.length_map, segment_bytes_length value.val { start := suffix, «end» := host.«end» } hle_ev]
              scalar_tac
            have hgn_len : GithubComNats.length = 10 := rfl
            have hlen_eq := congrArg List.length heq
            simp only [List.length_append, List.length_singleton, hlen_suf, hgn_len] at hlen_eq
            have hpre_eq :
                (LowerBytes (SegmentBytes value.val { start := host.start, «end» := i2 }) ++ [46]).length =
                (p ++ [46]).length := by
              simp only [List.length_append, List.length_singleton]
              scalar_tac
            exact (List.append_inj heq hpre_eq).2
    · rename_i hsuf_le
      have hsuf_eq_start : suffix = host.start := UScalar.eq_of_val_eq (by scalar_tac)
      have hlen10 : host.end.val - host.start.val = 10 := by scalar_tac
      apply WP.spec_mono (holds_ascii_lower_at_spec value suffix GITHUB_COM hfit)
      intro r hr
      rw [hr]
      have hiff := lower_bytes_segment_eq_github_com_iff value.val host hlen10 hle_ev
      have hiff' :
          (∀ j (hj : j < GITHUB_COM.length),
            AsciiLowerNat (value.val[suffix.val + j]'(by scalar_tac)) = GITHUB_COM.val[j].val) ↔
          LowerBytes (SegmentBytes value.val host) = GithubComNats := by
        rw [hiff]
        constructor
        · intro hall j hj
          simpa [hsuf_eq_start] using hall j hj
        · intro hall j hj
          simpa [hsuf_eq_start] using hall j hj
      rw [hiff']
      unfold IsGithubComHost
      constructor
      · intro heq
        exact Or.inl heq
      · rintro (heq | ⟨p, heq⟩)
        · exact heq
        · have hlen_eq := congrArg List.length heq
          unfold LowerBytes at hlen_eq
          rw [List.length_map, segment_bytes_length value.val host hle_ev, hlen10,
              List.length_append, List.length_append, List.length_singleton] at hlen_eq
          have hgn_len : GithubComNats.length = 10 := rfl
          rw [hgn_len] at hlen_eq
          scalar_tac

/-- `RepositorySource::of` の総合仕様。どの入力でも panic せず、
1. `Remote` を返すのは入力が空のときだけ（空でない入力は `Remote` にならない）。
2. `GhRepo` を返すとき、`owner` と `name` は入力値の中の空でない範囲であり、許可された文字だけからなり、`.` と `..` ではない。
3. `on_github_com` が真なら、先頭に `/` で区切られた有効なホストがあり、そのホストは `github.com` であるか末尾が `.github.com`（ASCII の大文字小文字を区別しない。空のラベルの `.github.com` も含む）である。 -/
theorem RepositorySource.of_spec (gh_repo : Slice Std.U8) :
    RepositorySource.of gh_repo ⦃ r =>
      (r = .Remote ↔ gh_repo.val = []) ∧
      (∀ owner repo on_github_com, r = .GhRepo owner repo on_github_com →
        ValidSegment gh_repo.val owner ∧
        ValidSegment gh_repo.val repo ∧
        (on_github_com = true →
          ∃ host : Segment,
            ValidSegment gh_repo.val host ∧
            host.start.val = 0 ∧
            host.end.val + 1 = owner.start.val ∧
            ∃ (hh : host.end.val < gh_repo.val.length),
              gh_repo.val[host.end.val]'hh = 47#u8 ∧
              IsGithubComHost (SegmentBytes gh_repo.val host))) ⦄ := by
  -- 筋: まず空かどうかで分岐し、空なら `Remote`、非空なら `find_slash` で `/` の位置を最大 3 回探す。
  -- 1 本または 2 本の `/` が見つかり、各セグメントが空でなく `is_valid`（2 本のときはさらにホストが
  -- `is_github_com`）を通った枝だけが `GhRepo` を返し、それ以外の非空枝はすべて `Malformed` を返す。
  unfold RepositorySource.of
  step as ⟨ empty, hempty ⟩
  split
  · rename_i hemp
    have hnil : gh_repo.val = [] := by
      have hlen0 : gh_repo.length = 0 := by
        have h := hempty.mp hemp
        exact h
      exact List.eq_nil_of_length_eq_zero hlen0
    simp only [WP.spec_ok, true_iff]
    exact ⟨hnil, fun _ _ _ h => nomatch h⟩
  · rename_i hne_emp
    have hne : gh_repo.val ≠ [] := by
      intro hnil
      apply hne_emp
      apply hempty.mpr
      simp [Slice.length, hnil]
    have hpos : 0 < gh_repo.length := List.length_pos_iff.mpr hne
    step as ⟨ first, hfirst0, hfirst_le, hfirst_no, hfirst_slash ⟩
    split
    · simp only [WP.spec_ok, reduceCtorEq, false_iff]
      exact ⟨hne, fun _ _ _ h => nomatch h⟩
    · rename_i hfirst_ne
      have hfirst_lt : first.val < gh_repo.length := by
        have hne_val : first.val ≠ gh_repo.length := fun heq => hfirst_ne (UScalar.eq_of_val_eq heq)
        scalar_tac
      have hfirst_is_slash : gh_repo.val[first.val]'hfirst_lt = 47#u8 := hfirst_slash hfirst_lt
      step as ⟨ i1, hi1 ⟩
      step as ⟨ second, hsec_ge, hsec_le, hsec_no, hsec_slash ⟩
      split
      · rename_i hsec_eq
        split
        · simp only [WP.spec_ok, reduceCtorEq, false_iff]
          exact ⟨hne, fun _ _ _ h => nomatch h⟩
        · rename_i hfirst_nz
          have hfirst_pos : 0 < first.val := by
            have hne_val : 0 ≠ first.val := fun heq => hfirst_nz (UScalar.eq_of_val_eq heq)
            scalar_tac
          split
          · simp only [WP.spec_ok, reduceCtorEq, false_iff]
            exact ⟨hne, fun _ _ _ h => nomatch h⟩
          · rename_i hi1_ne
            have hi1_lt : i1.val < gh_repo.length := by
              have hne_val : i1.val ≠ gh_repo.length := fun heq => hi1_ne (UScalar.eq_of_val_eq heq)
              scalar_tac
            have hb_owner : InBoundsNonEmpty gh_repo.val { start := 0#usize, «end» := first } :=
              ⟨hfirst_pos, Nat.le_of_lt hfirst_lt⟩
            have hb_name : InBoundsNonEmpty gh_repo.val { start := i1, «end» := Slice.len gh_repo } :=
              ⟨hi1_lt, Nat.le_refl _⟩
            step as ⟨ b1, hb1 ⟩
            split
            · rename_i hb1_true
              step as ⟨ b2, hb2 ⟩
              split
              · rename_i hb2_true
                simp only [WP.spec_ok, reduceCtorEq, false_iff]
                refine ⟨hne, ?_⟩
                rintro owner repo on_github_com heq
                cases heq
                exact ⟨hb1.mp hb1_true, hb2.mp hb2_true, fun h => Bool.noConfusion h⟩
              · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                exact ⟨hne, fun _ _ _ h => nomatch h⟩
            · simp only [WP.spec_ok, reduceCtorEq, false_iff]
              exact ⟨hne, fun _ _ _ h => nomatch h⟩
      · rename_i hsec_ne
        have hsec_lt : second.val < gh_repo.length := by
          have hne_val : second.val ≠ gh_repo.length := fun heq => hsec_ne (UScalar.eq_of_val_eq heq)
          scalar_tac
        step as ⟨ i3, hi3 ⟩
        step as ⟨ i4, hi4_ge, hi4_le, hi4_no, hi4_slash ⟩
        split
        · rename_i hi4_eq
          split
          · simp only [WP.spec_ok, reduceCtorEq, false_iff]
            exact ⟨hne, fun _ _ _ h => nomatch h⟩
          · rename_i hfirst_nz
            have hfirst_pos : 0 < first.val := by
              have hne_val : 0 ≠ first.val := fun heq => hfirst_nz (UScalar.eq_of_val_eq heq)
              scalar_tac
            split
            · simp only [WP.spec_ok, reduceCtorEq, false_iff]
              exact ⟨hne, fun _ _ _ h => nomatch h⟩
            · rename_i hi1_ne_sec
              have hi1_lt_sec : i1.val < second.val := by
                have hne_val : i1.val ≠ second.val := fun heq => hi1_ne_sec (UScalar.eq_of_val_eq heq)
                scalar_tac
              split
              · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                exact ⟨hne, fun _ _ _ h => nomatch h⟩
              · rename_i hi3_ne_len
                have hi3_lt_len : i3.val < gh_repo.length := by
                  have hne_val : i3.val ≠ gh_repo.length := fun heq => hi3_ne_len (UScalar.eq_of_val_eq heq)
                  scalar_tac
                have hb_host : InBoundsNonEmpty gh_repo.val { start := 0#usize, «end» := first } :=
                  ⟨hfirst_pos, Nat.le_of_lt hfirst_lt⟩
                have hb_owner : InBoundsNonEmpty gh_repo.val { start := i1, «end» := second } :=
                  ⟨hi1_lt_sec, Nat.le_of_lt hsec_lt⟩
                have hb_name : InBoundsNonEmpty gh_repo.val { start := i3, «end» := Slice.len gh_repo } :=
                  ⟨hi3_lt_len, Nat.le_refl _⟩
                step as ⟨ host_valid, hhost_valid ⟩
                split
                · rename_i hhv_true
                  step as ⟨ b1, hb1 ⟩
                  split
                  · rename_i hb1_true
                    step as ⟨ b2, hb2 ⟩
                    split
                    · rename_i hb2_true
                      step as ⟨ b3, hb3 ⟩
                      split
                      · rename_i hb3_true
                        simp only [WP.spec_ok, reduceCtorEq, false_iff]
                        refine ⟨hne, ?_⟩
                        rintro owner repo on_github_com heq
                        cases heq
                        refine ⟨hb1.mp hb1_true, hb2.mp hb2_true, fun _ => ?_⟩
                        refine ⟨{ start := 0#usize, «end» := first }, hhost_valid.mp hhv_true, rfl, ?_,
                          hfirst_lt, hfirst_is_slash, hb3.mp hb3_true⟩
                        exact hi1.symm
                      · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                        exact ⟨hne, fun _ _ _ h => nomatch h⟩
                    · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                      exact ⟨hne, fun _ _ _ h => nomatch h⟩
                  · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                    exact ⟨hne, fun _ _ _ h => nomatch h⟩
                · simp only [WP.spec_ok, reduceCtorEq, false_iff]
                  exact ⟨hne, fun _ _ _ h => nomatch h⟩
        · simp only [WP.spec_ok, reduceCtorEq, false_iff]
          exact ⟨hne, fun _ _ _ h => nomatch h⟩

/-- `RepositorySource::of` はどの入力でも panic しない（#68）。 -/
theorem RepositorySource.of_no_panic (gh_repo : Slice Std.U8) :
    RepositorySource.of gh_repo ⦃ _ => True ⦄ :=
  WP.spec_mono (RepositorySource.of_spec gh_repo) (fun _ _ => trivial)

/-- 空でない入力は `Remote` にならない（`GH_REPO` があれば remote に落ちない、#68）。 -/
theorem RepositorySource.of_nonempty_not_remote (gh_repo : Slice Std.U8) (hne : gh_repo.val ≠ []) :
    RepositorySource.of gh_repo ⦃ r => r ≠ .Remote ⦄ :=
  WP.spec_mono (RepositorySource.of_spec gh_repo) (fun _ h hr => hne (h.1.mp hr))

/-- `GhRepo` を返すとき、`owner` と `name` は入力値の中の空でない範囲であり、許可された文字だけからなり、
`.` と `..` ではない（#68）。 -/
theorem RepositorySource.of_gh_repo_segments (gh_repo : Slice Std.U8) :
    RepositorySource.of gh_repo ⦃ r =>
      ∀ owner repo on_github_com, r = .GhRepo owner repo on_github_com →
        ValidSegment gh_repo.val owner ∧ ValidSegment gh_repo.val repo ⦄ :=
  WP.spec_mono (RepositorySource.of_spec gh_repo)
    (fun _ h owner repo on_github_com hr =>
      let ⟨ho, hn, _⟩ := h.2 owner repo on_github_com hr
      ⟨ho, hn⟩)

/-- `on_github_com` が真なら、先頭に `/` で区切られた有効なホストがあり、そのホストは `github.com` であるか
末尾が `.github.com` である（ASCII の大文字小文字を区別しない。空のラベルの `.github.com` も含む、#68）。 -/
theorem RepositorySource.of_on_github_com_host (gh_repo : Slice Std.U8) :
    RepositorySource.of gh_repo ⦃ r =>
      ∀ owner repo, r = .GhRepo owner repo true →
        ∃ host : Segment,
          ValidSegment gh_repo.val host ∧
          host.start.val = 0 ∧
          host.end.val + 1 = owner.start.val ∧
          ∃ (hh : host.end.val < gh_repo.val.length),
            gh_repo.val[host.end.val]'hh = 47#u8 ∧
            IsGithubComHost (SegmentBytes gh_repo.val host) ⦄ :=
  WP.spec_mono (RepositorySource.of_spec gh_repo)
    (fun _ h owner repo hr => (h.2 owner repo true hr).2.2 rfl)

end fraktory_tool_decision
