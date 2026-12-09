import FraktoryVerification.Generated.FraktoryToolDecision
import FraktoryVerification.Tooling.Workflow

/-!
# `crates/fraktory-tool-decision/src/workflow/thread_fix_commits` の証明

`models/tooling/thread_fix_commits.qnt` の不変条件に対応する定理を、Aeneas が生成した
`fraktory_tool_decision.workflow.thread_fix_commits` の定義に対して証明する。
-/

namespace fraktory_tool_decision.ThreadFixCommits

open Aeneas Aeneas.Std WP
open fraktory_tool_decision.Workflow
open workflow.thread_fix_commits.merge_group_status_verdict
open workflow.thread_fix_commits.reply_input
open workflow.thread_fix_commits.reply_verdict
open workflow.thread_fix_commits.check_verdict
open local_gate.evidence.since_verdict

/-- `MergeGroupStatusVerdict::is_success` は `Success` のときだけ `true` を返す。 -/
@[step]
theorem merge_group_status_is_success_spec (v : MergeGroupStatusVerdict) :
    MergeGroupStatusVerdict.is_success v ⦃ b =>
      b = true ↔ v = MergeGroupStatusVerdict.Success ⦄ := by
  cases v <;> simp [MergeGroupStatusVerdict.is_success]

/-- `ReplyVerdict::allows` は `Skip` または `Pass` のときだけ `true` を返す。 -/
@[step]
theorem reply_verdict_allows_spec (v : ReplyVerdict) :
    ReplyVerdict.allows v ⦃ b =>
      b = true ↔ v = ReplyVerdict.Skip ∨ v = ReplyVerdict.Pass ⦄ := by
  cases v <;> simp [ReplyVerdict.allows]

/-- `CheckVerdict::passes` は `Pass` のときだけ `true` を返す。 -/
@[step]
theorem check_verdict_passes_spec (v : CheckVerdict) :
    CheckVerdict.passes v ⦃ b =>
      b = true ↔ v = CheckVerdict.Pass ⦄ := by
  cases v <;> simp [CheckVerdict.passes]

/-- `CheckVerdict::exit_code` は `Pass` を 0、違反・未読返信を 1、`FailApiError` を 2 に写す。 -/
@[step]
theorem check_verdict_exit_code_spec (v : CheckVerdict) :
    CheckVerdict.exit_code v ⦃ c =>
      (v = CheckVerdict.Pass ↔ c = 0#u8) ∧
      ((v = CheckVerdict.FailUnreadReplies ∨ v = CheckVerdict.FailViolations) ↔ c = 1#u8) ∧
      (v = CheckVerdict.FailApiError ↔ c = 2#u8) ⦄ := by
  cases v <;> simp [CheckVerdict.exit_code]

/-- `decide_merge_group_status` が `Success` を返すのは、`merge-group-pr`・`merge-group-review`・`fix-commits` の
3 ジョブすべてがちょうど `success` のときだけ。1 件でも非 `success` なら理由付きの失敗判定を返す（Fail Closed）。

Quint: `models/tooling/thread_fix_commits.qnt` の `statusSuccessRequiresAllThreeJobs` -/
@[step]
theorem statusSuccessRequiresAllThreeJobs
    (pr_result review_result fix_commits_result : Slice Std.U8) :
    workflow.thread_fix_commits.decide.decide_merge_group_status pr_result review_result fix_commits_result ⦃ v =>
      (v = MergeGroupStatusVerdict.Success ↔
        Success pr_result ∧ Success review_result ∧ Success fix_commits_result) ∧
      (v = MergeGroupStatusVerdict.FailPrResolve ↔ ¬ Success pr_result) ∧
      (v = MergeGroupStatusVerdict.FailReview ↔ Success pr_result ∧ ¬ Success review_result) ∧
      (v = MergeGroupStatusVerdict.FailFixCommits ↔
        Success pr_result ∧ Success review_result ∧ ¬ Success fix_commits_result) ⦄ := by
  unfold workflow.thread_fix_commits.decide.decide_merge_group_status
  step as ⟨ bpr, hbpr ⟩
  cases bpr
  · have hpr : ¬ Success pr_result := fun h => Bool.false_ne_true (hbpr.mpr h)
    simp [hpr]
  · have hpr : Success pr_result := hbpr.mp rfl
    simp only [↓reduceIte]
    step as ⟨ brev, hbrev ⟩
    cases brev
    · have hrev : ¬ Success review_result := fun h => Bool.false_ne_true (hbrev.mpr h)
      simp [hpr, hrev]
    · have hrev : Success review_result := hbrev.mp rfl
      simp only [↓reduceIte]
      step as ⟨ bfix, hbfix ⟩
      cases bfix
      · have hfix : ¬ Success fix_commits_result := fun h => Bool.false_ne_true (hbfix.mpr h)
        simp [hpr, hrev, hfix]
      · have hfix : Success fix_commits_result := hbfix.mp rfl
        simp [hpr, hrev, hfix]

/-- 解決済み・非ボット・修正主張の返信が未 push コミットを 1 件でも引いていれば、`REQUIRE_SHA_SINCE` の前後を問わず
必ず `FailUnpushedCommit` を返す。

Quint: `models/tooling/thread_fix_commits.qnt` の `unpushedCommitAlwaysRejected` -/
@[step]
theorem unpushedCommitAlwaysRejected
    (input : ReplyInput)
    (hres : input.is_resolved = true)
    (hbot : input.is_bot = false)
    (hfix : input.claims_fix = true)
    (hunp : input.unpushed_count > 0#u64) :
    workflow.thread_fix_commits.decide.decide_reply input ⦃ v =>
      v = ReplyVerdict.FailUnpushedCommit ⦄ := by
  unfold workflow.thread_fix_commits.decide.decide_reply
  rw [hres, hbot, hfix]
  simp [hunp]

/-- 解決済み・非ボット・修正主張の返信で未 push が 0 件かつ SHA 引用が 0 件のとき、許可される（`Pass`）のは
`SinceVerdict.Grandfathered` のときだけ。`Enforce` では `FailMissingSha`、`InvalidTimestamp` では `FailInvalidTimestamp`。

Quint: `models/tooling/thread_fix_commits.qnt` の `missingShaEnforcedFromCutoff` -/
@[step]
theorem missingShaEnforcedFromCutoff
    (input : ReplyInput)
    (hres : input.is_resolved = true)
    (hbot : input.is_bot = false)
    (hfix : input.claims_fix = true)
    (hunp : input.unpushed_count = 0#u64)
    (hcited : input.cited_count = 0#u64) :
    workflow.thread_fix_commits.decide.decide_reply input ⦃ v =>
      ((v = ReplyVerdict.Skip ∨ v = ReplyVerdict.Pass) ↔ input.since_verdict = SinceVerdict.Grandfathered) ∧
      (v = ReplyVerdict.FailMissingSha ↔ input.since_verdict = SinceVerdict.Enforce) ∧
      (v = ReplyVerdict.FailInvalidTimestamp ↔ input.since_verdict = SinceVerdict.InvalidTimestamp) ⦄ := by
  unfold workflow.thread_fix_commits.decide.decide_reply
  rw [hres, hbot, hfix, hunp, hcited]
  have h0 : ¬ (0#u64 > 0#u64) := by decide
  simp only [↓reduceIte, Bool.false_eq_true, h0]
  cases input.since_verdict <;> simp

/-- `decide_check` が `Pass` を返すのは API 正常・未読スレッド 0 件・違反 0 件のときだけ。API 失敗時は常に Fail Closed で
`FailApiError` を返す。

Quint: `models/tooling/thread_fix_commits.qnt` の `checkFailClosedAndExitCode` -/
@[step]
theorem checkFailClosedAndExitCode
    (api_failed : Bool) (unread_threads violation_count : Std.U64) :
    workflow.thread_fix_commits.decide.decide_check api_failed unread_threads violation_count ⦃ v =>
      (v = CheckVerdict.Pass ↔ api_failed = false ∧ unread_threads = 0#u64 ∧ violation_count = 0#u64) ∧
      (v = CheckVerdict.FailApiError ↔ api_failed = true) ⦄ := by
  unfold workflow.thread_fix_commits.decide.decide_check
  cases api_failed
  · by_cases hunr : unread_threads > 0#u64
    · have hunr_ne : unread_threads ≠ 0#u64 := by
        intro h
        rw [h] at hunr
        exact absurd hunr (by decide)
      simp [hunr, hunr_ne]
    · have hunr_eq : unread_threads = 0#u64 := by scalar_tac
      by_cases hviol : violation_count > 0#u64
      · have hviol_ne : violation_count ≠ 0#u64 := by
          intro h
          rw [h] at hviol
          exact absurd hviol (by decide)
        simp [hunr, hviol, hviol_ne]
      · have hviol_eq : violation_count = 0#u64 := by scalar_tac
        simp [hunr_eq, hviol_eq]
  · simp

@[step]
theorem skip_leading_ws_spec (body : Slice Std.U8) :
    workflow.thread_fix_commits.decide.skip_leading_ws body ⦃ r => r.val ≤ body.length ⦄ := by
  unfold workflow.thread_fix_commits.decide.skip_leading_ws workflow.thread_fix_commits.decide.skip_leading_ws_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => body.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ body.length)
  · intro i hi
    unfold workflow.thread_fix_commits.decide.skip_leading_ws_loop.body
    step*
  · scalar_tac

@[step]
theorem starts_with_at_loop_spec (body : Slice Std.U8) (offset : Std.Usize) («prefix» : Slice Std.U8) (i : Std.Usize)
    (_hb : offset.val + «prefix».length ≤ body.length) (hi : i.val ≤ «prefix».length) :
    workflow.thread_fix_commits.decide.starts_with_at_loop body offset «prefix» i ⦃ _ => True ⦄ := by
  unfold workflow.thread_fix_commits.decide.starts_with_at_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => «prefix».length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ «prefix».length)
  · intro idx hidx
    unfold workflow.thread_fix_commits.decide.starts_with_at_loop.body
    step*
  · exact hi

@[step]
theorem starts_with_at_no_panic (body : Slice Std.U8) (offset : Std.Usize) («prefix» : Slice Std.U8) :
    workflow.thread_fix_commits.decide.starts_with_at body offset «prefix» ⦃ _ => True ⦄ := by
  unfold workflow.thread_fix_commits.decide.starts_with_at
  step*

/-- `starts_with_fix_word` は任意のバイト列で panic せずに終了する。 -/
theorem starts_with_fix_word_no_panic (body : Slice Std.U8) :
    workflow.thread_fix_commits.decide.starts_with_fix_word body ⦃ _ => True ⦄ := by
  unfold workflow.thread_fix_commits.decide.starts_with_fix_word
  step*

end fraktory_tool_decision.ThreadFixCommits
