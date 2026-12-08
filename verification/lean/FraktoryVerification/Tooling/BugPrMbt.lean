import FraktoryVerification.Generated.FraktoryToolDecision

/-!
# `crates/fraktory-tool-decision/src/workflow/bug_pr_mbt` の証明

`models/tooling/bug_pr_mbt.qnt` の不変条件に対応する定理を、Aeneas が生成した
`fraktory_tool_decision.workflow.bug_pr_mbt` の定義に対して証明する。
-/

namespace fraktory_tool_decision.BugPrMbt

open Aeneas Aeneas.Std WP
open workflow.bug_pr_mbt.event_kind
open workflow.bug_pr_mbt.triage_input
open workflow.bug_pr_mbt.triage_decision
open workflow.bug_pr_mbt.shift_left_input
open workflow.bug_pr_mbt.shift_left_verdict
open workflow.bug_pr_mbt.bug_pr_outcome
open local_gate.evidence.since_verdict

/-- `TriageDecision::should_judge` は `Judge` のときだけ `true` を返す。 -/
@[step]
theorem triage_should_judge_spec (d : TriageDecision) :
    TriageDecision.should_judge d ⦃ b =>
      b = true ↔ d = TriageDecision.Judge ⦄ := by
  cases d <;> simp [TriageDecision.should_judge]

/-- `TriageDecision::exits_cleanly` は 3 種の Skip 判定のときだけ `true` を返す。 -/
@[step]
theorem triage_exits_cleanly_spec (d : TriageDecision) :
    TriageDecision.exits_cleanly d ⦃ b =>
      b = true ↔
        d = TriageDecision.SkipNonBug ∨
        d = TriageDecision.SkipGrandfathered ∨
        d = TriageDecision.SkipUnsupportedEvent ⦄ := by
  cases d <;> simp [TriageDecision.exits_cleanly]

/-- `ShiftLeftVerdict::passes` は `PassWithCheck` または `PassWithReason` のときだけ `true` を返す。 -/
@[step]
theorem shift_left_passes_spec (v : ShiftLeftVerdict) :
    ShiftLeftVerdict.passes v ⦃ b =>
      b = true ↔ v = ShiftLeftVerdict.PassWithCheck ∨ v = ShiftLeftVerdict.PassWithReason ⦄ := by
  cases v <;> simp [ShiftLeftVerdict.passes]

/-- `BugPrOutcome::exit_code` は Pass/Skip を 0、FailShiftLeft を 1、Fail Closed 系を 2 に写す。

Quint: `models/tooling/bug_pr_mbt.qnt` の `outcomeExitCodeMatchesVerdict` -/
@[step]
theorem outcomeExitCodeMatchesVerdict (o : BugPrOutcome) :
    BugPrOutcome.exit_code o ⦃ c =>
      ((o = BugPrOutcome.Pass ∨ o = BugPrOutcome.Skip) ↔ c = 0#u8) ∧
      (o = BugPrOutcome.FailShiftLeft ↔ c = 1#u8) ∧
      ((o = BugPrOutcome.FailInvalidTimestamp ∨ o = BugPrOutcome.FailApiError) ↔ c = 2#u8) ⦄ := by
  cases o <;> simp [BugPrOutcome.exit_code]

/-- GitHub API 失敗時は常に Fail Closed で `FailApiError` を返す。

Quint: `models/tooling/bug_pr_mbt.qnt` の `apiErrorAlwaysFailsClosed` -/
@[step]
theorem apiErrorAlwaysFailsClosed (input : TriageInput) (hapi : input.api_failed = true) :
    workflow.bug_pr_mbt.decide.decide_triage input ⦃ d => d = TriageDecision.FailApiError ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_triage
  rw [hapi]
  simp

/-- `merge_group` イベントでバグなし・API 正常・Enforce のときは `SkipNonBug` を返し異常終了しない。

Quint: `models/tooling/bug_pr_mbt.qnt` の `mergeGroupNonBugSkipsCleanly` -/
@[step]
theorem mergeGroupNonBugSkipsCleanly
    (input : TriageInput)
    (hev : input.event = EventKind.MergeGroup)
    (hapi : input.api_failed = false)
    (hsince : input.since_verdict = SinceVerdict.Enforce)
    (hcnt : input.closed_bug_issue_count = 0#u32)
    (hlabel : input.has_bug_label = false)
    (hdecl : input.has_mbt_or_shift_left_declaration = false) :
    workflow.bug_pr_mbt.decide.decide_triage input ⦃ d => d = TriageDecision.SkipNonBug ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_triage
  rw [hapi, hev, hsince, hcnt, hlabel, hdecl]
  simp

/-- `--since` カットオフより前の PR は `SkipGrandfathered` でスキップされる。

Quint: `models/tooling/bug_pr_mbt.qnt` の `grandfatheredSkipsBeforeCutoff` -/
@[step]
theorem grandfatheredSkipsBeforeCutoff
    (input : TriageInput)
    (hapi : input.api_failed = false)
    (hsince : input.since_verdict = SinceVerdict.Grandfathered)
    (hscope : input.event = EventKind.MergeGroup ∨
      ((input.event = EventKind.PullRequest ∨ input.event = EventKind.WorkflowDispatch) ∧
        input.targets_default_branch = true)) :
    workflow.bug_pr_mbt.decide.decide_triage input ⦃ d => d = TriageDecision.SkipGrandfathered ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_triage
  rw [hapi]
  rcases hscope with hmg | ⟨hpr, hdef⟩
  · rw [hmg, hsince]
    simp
  · rcases hpr with h1 | h2
    · rw [h1, hdef, hsince]
      simp
    · rw [h2, hdef, hsince]
      simp

/-- 不正な日時形式は必ず Fail Closed で `FailInvalidTimestamp` を返す。

Quint: `models/tooling/bug_pr_mbt.qnt` の `invalidTimestampAlwaysFailsClosed` -/
@[step]
theorem invalidTimestampAlwaysFailsClosed
    (input : TriageInput)
    (hapi : input.api_failed = false)
    (hsince : input.since_verdict = SinceVerdict.InvalidTimestamp)
    (hscope : input.event = EventKind.MergeGroup ∨
      ((input.event = EventKind.PullRequest ∨ input.event = EventKind.WorkflowDispatch) ∧
        input.targets_default_branch = true)) :
    workflow.bug_pr_mbt.decide.decide_triage input ⦃ d => d = TriageDecision.FailInvalidTimestamp ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_triage
  rw [hapi]
  rcases hscope with hmg | ⟨hpr, hdef⟩
  · rw [hmg, hsince]
    simp
  · rcases hpr with h1 | h2
    · rw [h1, hdef, hsince]
      simp
    · rw [h2, hdef, hsince]
      simp

/-- shift-left 通過は見出し・一意な有効段・有効な検査または有効な理由の排他的記載の全てを満たすときだけ成立する。

Quint: `models/tooling/bug_pr_mbt.qnt` の `shiftLeftPassRequiresHeadingStageAndEvidence` -/
@[step]
theorem shiftLeftPassRequiresHeadingStageAndEvidence (input : ShiftLeftInput) :
    workflow.bug_pr_mbt.decide.decide_shift_left input ⦃ v =>
      (v = ShiftLeftVerdict.PassWithCheck ∨ v = ShiftLeftVerdict.PassWithReason) ↔
        (input.has_heading = true ∧
          input.stage_count = 1#u32 ∧
          input.stage_valid = true ∧
          ((input.has_check_entry = true ∧ input.check_has_evidence = true ∧ input.has_reason_entry = false) ∨
           (input.has_reason_entry = true ∧ input.reason_valid = true ∧ input.has_check_entry = false))) ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_shift_left
  cases hhead : input.has_heading
  · simp
  · by_cases hzero : input.stage_count = 0#u32
    · rw [hzero]
      simp
    · by_cases hgt : input.stage_count > 1#u32
      · have hne1 : input.stage_count ≠ 1#u32 := by
          intro heq
          rw [heq] at hgt
          exact absurd hgt (by decide)
        simp [hzero, hgt, hne1]
      · have heq1 : input.stage_count = 1#u32 := by
          have h0 : input.stage_count.val ≠ 0 := fun h => hzero (by
            cases hsc : input.stage_count
            simp [hsc] at h
            scalar_tac)
          have hle : input.stage_count.val ≤ 1 := by scalar_tac
          scalar_tac
        rw [heq1]
        have h1ne0 : (1#u32 = 0#u32) = False := by decide
        have h1gt1 : (1#u32 > 1#u32) = False := by decide
        simp only [h1ne0, h1gt1, ↓reduceIte, true_and]
        cases hvalid : input.stage_valid
        · simp
        · cases hchk : input.has_check_entry <;>
          cases hchkev : input.check_has_evidence <;>
          cases hrsn : input.has_reason_entry <;>
          cases hrsnv : input.reason_valid <;>
          simp

/-- `decide_bug_pr` の総合判定仕様。 -/
@[step]
theorem decide_bug_pr_spec (triage : TriageDecision) (failed_issue_count : Std.U32) :
    workflow.bug_pr_mbt.decide.decide_bug_pr triage failed_issue_count ⦃ o =>
      (triage = TriageDecision.FailApiError → o = BugPrOutcome.FailApiError) ∧
      (triage = TriageDecision.FailInvalidTimestamp → o = BugPrOutcome.FailInvalidTimestamp) ∧
      ((triage = TriageDecision.SkipNonBug ∨ triage = TriageDecision.SkipGrandfathered ∨
        triage = TriageDecision.SkipUnsupportedEvent) → o = BugPrOutcome.Skip) ∧
      (triage = TriageDecision.Judge ∧ failed_issue_count = 0#u32 → o = BugPrOutcome.Pass) ∧
      (triage = TriageDecision.Judge ∧ failed_issue_count ≠ 0#u32 → o = BugPrOutcome.FailShiftLeft) ⦄ := by
  unfold workflow.bug_pr_mbt.decide.decide_bug_pr
  cases triage
  · by_cases hzero : failed_issue_count = 0#u32 <;> simp [hzero]
  · simp
  · simp
  · simp
  · simp
  · simp

end fraktory_tool_decision.BugPrMbt
