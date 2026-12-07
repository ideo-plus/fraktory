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
        simp_all
      · rename_i hxy
        have hxy' : x = y := UScalar.eq_of_val_eq (by simpa using hxy)
        step as ⟨ i', hi' ⟩
        have hti : a'.val.take i'.val = b'.val.take i'.val := by
          rw [hi', take_succ_of_lt _ _ (by scalar_tac), take_succ_of_lt _ _ (by scalar_tac), hipre, ← hx, ← hy,
            hxy']
        have hi'20 : i'.val ≤ 20 := by scalar_tac
        have hdec : 20 - i'.val < 20 - i.val := by scalar_tac
        simp_all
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
        have h3 : true = true ↔ ∃ b ∈ bs.val.take i'.val, b ≠ Bucket.Pass := by
          rw [ht]
          simp
        have hdec : bs.length - i'.val < bs.length - i.val := by scalar_tac
        simp_all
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
    have hnil : bs.val = [] := by simp_all [Slice.length]
    simp [WP.spec_ok, Summary, hnil]
  · rename_i hb
    have hne : bs.val ≠ [] := by
      intro hnil
      simp_all [Slice.length]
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
  unfold merge_pr.decide.decide
  step* <;> simp_all [OutcomeOf, PassesBeforeMerge, MergeConfirmed, merge_pr.decide.MAX_REVIEW_THREADS]

/-- マージ（キューへの投入、`--auto`、通常のマージ）を求めるのは、マージの前の条件がすべて通り、`--dry-run` で
ないときだけ。固定する HEAD は、読んだ PR の HEAD と等しい。 -/
theorem decide_merge_spec (r : Request) (o : Observations) :
    merge_pr.decide.decide r o ⦃ s => ∀ h,
      (s = .Observe (.Enqueue h) ∨ s = .Observe (.AutoMerge h) ∨ s = .Observe (.PlainMerge h)) →
      PassesBeforeMerge r o h ∧ r.dry_run = false ⦄ := by
  unfold merge_pr.decide.decide
  step* <;> simp_all [PassesBeforeMerge, merge_pr.decide.MAX_REVIEW_THREADS]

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
  cases g <;> cases u <;> step* <;> simp_all [OutcomeOf]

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
  step* <;> simp_all [NotObserved]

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
  -- 筋: 前提はマージの前の観測をすべて決め、キューの観測もキューにあると言う。`decide` の枝のうち前提と矛盾しない
  -- のは、キューにあることを理由に終わる枝だけで、その理由の語は PARTIAL_SUCCESS である。ほかの枝は、場合分けの
  -- 仮定（観測の値、スレッドの数の比較、`CommitId.same` の結果）が前提と矛盾する。
  obtain ⟨hdry, ⟨h, hpr, hhead, ⟨c, hc, hcg, hcu⟩, ⟨t, ht, htt, htu⟩, hre, ⟨n, hac, hn⟩⟩, hqueue⟩ := hq
  unfold merge_pr.decide.decide merge_pr.decide.MAX_REVIEW_THREADS
  rcases hqueue with hmq | ⟨hmq, heq⟩ | ⟨hmq, e, ham⟩ | ⟨hmq, ham, hpm⟩ <;>
    step* <;> first | (simp [OutcomeOf]; done) | agrind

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

end fraktory_tool_decision
