import FraktoryVerification.Generated.FraktoryToolDecision
import FraktoryVerification.Tooling.MutateModel
open Aeneas Aeneas.Std Result

/-!
ローカル形式検証ゲート（`fraktory_tool_decision::local_gate`）の証明。

翻訳元の Quint のモデルは `models/tooling/local_gate.qnt` で、定理の名前はその不変条件の名前に合わせる。
`sorry`・独自公理は一切使わず、明示的な補題と書き換えで証明する。

| Quint の不変条件 | 定理 |
| --- | --- |
| `prePushSkipsHeavyPhases` | `prePushSkipsHeavyPhases` |
| `fullModeAlwaysRunsRustFast` | `fullModeAlwaysRunsRustFast` |
| `spoofedCiAlwaysRejected` | `spoofedCiAlwaysRejected` |
| `spoofedGuardEnvAlwaysRejected` | `spoofedGuardEnvAlwaysRejected` |
| `hostOrchestrationIsFailClosed` | `hostOrchestrationIsFailClosed` |
| `realCiWithToolsRunsDirectly` | `realCiWithToolsRunsDirectly` |
| `invalidExemptionAlwaysRejected` | `invalidExemptionAlwaysRejected` |
| `uncoveredProdRustRejected` | `uncoveredProdRustRejected` |
| `coveredOrValidExemptionPasses` | `coveredOrValidExemptionPasses` |
| `localNeverParallelizes` | `localNeverParallelizes` |
| `spoofedCiNeverParallelizes` | `spoofedCiNeverParallelizes` |
| `spoofedGuardEnvNeverParallelizes` | `spoofedGuardEnvNeverParallelizes` |
| `ciParallelismBounded` | `ciParallelismBounded` |
-/

namespace fraktory_tool_decision.LocalGate

open local_gate.evidence.input local_gate.evidence.outcome local_gate.evidence.decide
open local_gate.evidence.exemption_kind local_gate.evidence.exemption_record local_gate.evidence.exemption_parse
open local_gate.mode.input local_gate.mode.reject_reason local_gate.mode.execution_mode
open local_gate.mode.parallelism_decision
open local_gate.plan.flags

/-! ### 形式検証証拠（`local_gate::evidence::decide`） -/

/-- 無効な Lean 対象外宣言が 1 件でもあれば必ず拒否する。

Quint: `models/tooling/local_gate.qnt` の `invalidExemptionAlwaysRejected` -/
theorem invalidExemptionAlwaysRejected (input : EvidenceInput) (h : input.has_invalid_exemption = true) :
    local_gate.evidence.decide.decide input ⦃ r => r = .RejectedInvalidExemption ⦄ := by
  unfold local_gate.evidence.decide.decide
  simp [h]

/-- 本番 Rust 変更があり、検証対象外かつ有効な宣言もなければ必ず拒否する。

Quint: `models/tooling/local_gate.qnt` の `uncoveredProdRustRejected` -/
theorem uncoveredProdRustRejected (input : EvidenceInput)
    (hp : input.prod_rust_changed = true)
    (hc : input.covered_by_verification = false)
    (hv : input.has_valid_exemption = false)
    (hi : input.has_invalid_exemption = false) :
    local_gate.evidence.decide.decide input ⦃ r => r = .RejectedUncovered ⦄ := by
  unfold local_gate.evidence.decide.decide
  simp [hp, hc, hv, hi]

/-- 本番 Rust 変更があり、無効な宣言がなく、検証対象または有効な宣言があれば通る。

Quint: `models/tooling/local_gate.qnt` の `coveredOrValidExemptionPasses` -/
theorem coveredOrValidExemptionPasses (input : EvidenceInput)
    (hp : input.prod_rust_changed = true)
    (hi : input.has_invalid_exemption = false)
    (hok : input.covered_by_verification = true ∨ input.has_valid_exemption = true) :
    local_gate.evidence.decide.decide input ⦃ r => r = .Passed ⦄ := by
  unfold local_gate.evidence.decide.decide
  rcases hok with hc | hv
  · simp [hp, hi, hc]
  · cases input.covered_by_verification <;> simp [hp, hi, hv]

/-- 本番 Rust 変更が無く、無効な宣言も無ければ証拠検査は不要。 -/
theorem evidenceNotRequiredWhenNoProdRust (input : EvidenceInput)
    (hp : input.prod_rust_changed = false)
    (hi : input.has_invalid_exemption = false) :
    local_gate.evidence.decide.decide input ⦃ r => r = .NotRequired ⦄ := by
  unfold local_gate.evidence.decide.decide
  simp [hp, hi]

/-! ### Fail Closed 実行モード判定（`local_gate::mode::decide`） -/

/-- `GITHUB_ACTIONS` 未設定で `CI` 環境変数を立てた場合は必ず拒否する。

Quint: `models/tooling/local_gate.qnt` の `spoofedCiAlwaysRejected` -/
theorem spoofedCiAlwaysRejected (input : ModeInput)
    (hga : input.github_actions = false)
    (hci : input.ci_env_set = true) :
    local_gate.mode.decide.decide input ⦃ r => r = .Reject .SpoofedCi ⦄ := by
  unfold local_gate.mode.decide.decide
  simp [hga, hci]

/-- 内部ガード環境変数の手打ち迂回は必ず拒否する。

Quint: `models/tooling/local_gate.qnt` の `spoofedGuardEnvAlwaysRejected` -/
theorem spoofedGuardEnvAlwaysRejected (input : ModeInput)
    (hga : input.github_actions = false)
    (hci : input.ci_env_set = false)
    (hg : input.guard_env_spoofed = true) :
    local_gate.mode.decide.decide input ⦃ r => r = .Reject .SpoofedGuardEnv ⦄ := by
  unfold local_gate.mode.decide.decide
  simp [hga, hci, hg]

/-- ホスト側オーケストレーションが許可されるのは、非 CI・偽装なし・札外・heavy-queue あり・必要道具ありのときだけ。

Quint: `models/tooling/local_gate.qnt` の `hostOrchestrationIsFailClosed` -/
theorem hostOrchestrationIsFailClosed (input : ModeInput) :
    local_gate.mode.decide.decide input ⦃ r =>
      (r = .HostOrchestrateSpark ∨ r = .HostOrchestrateLocal) →
        input.github_actions = false ∧
        input.ci_env_set = false ∧
        input.guard_env_spoofed = false ∧
        input.phase1_only = false ∧
        input.heavy_queue_held = false ∧
        input.has_heavy_queue = true ∧
        (input.needs_formal_tools = false ∨ input.has_required_tools = true) ⦄ := by
  unfold local_gate.mode.decide.decide
  obtain ⟨ga, ci, gs, hq_loc, p1, held, rem, hq, need, tools⟩ := input
  cases ga <;> cases ci <;> cases gs <;> cases p1 <;> cases held <;>
    cases hq <;> cases need <;> cases tools <;> cases hq_loc <;> cases rem <;> simp

/-- 本物の GitHub Actions で必要道具が揃っていれば直接実行する。

Quint: `models/tooling/local_gate.qnt` の `realCiWithToolsRunsDirectly` -/
theorem realCiWithToolsRunsDirectly (input : ModeInput)
    (hga : input.github_actions = true)
    (hok : input.phase1_only = true ∨ input.needs_formal_tools = false ∨ input.has_required_tools = true) :
    local_gate.mode.decide.decide input ⦃ r => r = .DirectCi ⦄ := by
  unfold local_gate.mode.decide.decide
  obtain ⟨ga, ci, gs, hq_loc, p1, held, rem, hq, need, tools⟩ := input
  simp only at hga hok
  subst hga
  cases p1 <;> cases need <;> cases tools <;> simp at hok ⊢

/-- 必要な形式検証道具が欠けている場合、非 Phase1 モードでは必ず拒否する。 -/
theorem missingFormalToolsRejected (input : ModeInput)
    (hp1 : input.phase1_only = false)
    (hneed : input.needs_formal_tools = true)
    (htools : input.has_required_tools = false) :
    local_gate.mode.decide.decide input ⦃ r => ∃ reason, r = .Reject reason ⦄ := by
  unfold local_gate.mode.decide.decide
  obtain ⟨ga, ci, gs, hq_loc, p1, held, rem, hq, need, tools⟩ := input
  simp only at hp1 hneed htools
  subst hp1 hneed htools
  cases ga <;> cases ci <;> cases gs <;> cases held <;> cases hq <;> simp

/-! ### Apalache 並列数判定（`local_gate::mode::parallelism`） -/

/-- 非 GitHub Actions（ローカル Mac）では絶対に並列化しない（`Jobs 1` または `Reject`）。

Quint: `models/tooling/local_gate.qnt` の `localNeverParallelizes` -/
theorem localNeverParallelizes (ci_env_set guard_env_spoofed : Bool) (requested_jobs : Std.U8) :
    local_gate.mode.parallelism.decide_apalache_jobs false ci_env_set guard_env_spoofed requested_jobs ⦃ r =>
      match r with
      | .Jobs j => j.val = 1 ∧ ci_env_set = false ∧ guard_env_spoofed = false
      | .Reject _ => True ⦄ := by
  unfold local_gate.mode.parallelism.decide_apalache_jobs
  cases ci_env_set <;> cases guard_env_spoofed <;> simp

/-- `GITHUB_ACTIONS` 未設定で `CI` 環境変数を立てた場合は並列数判定でも必ず `SpoofedCi` で拒否する。

Quint: `models/tooling/local_gate.qnt` の `spoofedCiNeverParallelizes` -/
theorem spoofedCiNeverParallelizes (guard_env_spoofed : Bool) (requested_jobs : Std.U8) :
    local_gate.mode.parallelism.decide_apalache_jobs false true guard_env_spoofed requested_jobs ⦃ r =>
      r = .Reject .SpoofedCi ⦄ := by
  unfold local_gate.mode.parallelism.decide_apalache_jobs
  simp

/-- 内部ガード環境変数の手打ち迂回は並列数判定でも必ず `SpoofedGuardEnv` で拒否する。

Quint: `models/tooling/local_gate.qnt` の `spoofedGuardEnvNeverParallelizes` -/
theorem spoofedGuardEnvNeverParallelizes (requested_jobs : Std.U8) :
    local_gate.mode.parallelism.decide_apalache_jobs false false true requested_jobs ⦃ r =>
      r = .Reject .SpoofedGuardEnv ⦄ := by
  unfold local_gate.mode.parallelism.decide_apalache_jobs
  simp

/-- 本物の GitHub Actions で返される並列数は常に 1 以上 3 以下。

Quint: `models/tooling/local_gate.qnt` の `ciParallelismBounded` -/
theorem ciParallelismBounded (ci_env_set guard_env_spoofed : Bool) (requested_jobs : Std.U8) :
    local_gate.mode.parallelism.decide_apalache_jobs true ci_env_set guard_env_spoofed requested_jobs ⦃ r =>
      ∃ j, r = .Jobs j ∧ 1 ≤ j.val ∧ j.val ≤ 3 ⦄ := by
  unfold local_gate.mode.parallelism.decide_apalache_jobs
  simp only [↓reduceIte, local_gate.mode.parallelism.DEFAULT_CI_APALACHE_JOBS,
    local_gate.mode.parallelism.MAX_CI_APALACHE_JOBS]
  split
  · simp only [WP.spec_ok]
    exact ⟨3#u8, rfl, by scalar_tac, by scalar_tac⟩
  · split
    · simp only [WP.spec_ok]
      exact ⟨3#u8, rfl, by scalar_tac, by scalar_tac⟩
    · simp only [WP.spec_ok]
      exact ⟨requested_jobs, rfl, by scalar_tac, by scalar_tac⟩

/-! ### フェーズ選択（`local_gate::plan`） -/

@[step]
theorem starts_with_loop_spec (path : Slice Std.U8) (start : Std.Usize) (prefix_ : Slice Std.U8) (i : Std.Usize)
    (_hb : start.val + prefix_.length ≤ path.length) (hi : i.val ≤ prefix_.length) :
    local_gate.plan.decide.starts_with_loop path start prefix_ i ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.starts_with_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => prefix_.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ prefix_.length)
  · intro idx hidx
    unfold local_gate.plan.decide.starts_with_loop.body
    step*
  · exact hi

@[step]
theorem starts_with_spec (path : Slice Std.U8) (start «end» : Std.Usize) (prefix_ : Slice Std.U8) :
    local_gate.plan.decide.starts_with path start «end» prefix_ ⦃ b =>
      b = true → start.val + prefix_.length ≤ «end».val ∧ «end».val ≤ path.length ⦄ := by
  unfold local_gate.plan.decide.starts_with
  step*

@[step]
theorem is_prod_rust_loop0_spec (path : Slice Std.U8) («end» slash : Std.Usize)
    (_he : «end».val ≤ path.length) (hs : slash.val ≤ «end».val) :
    local_gate.plan.decide.is_prod_rust_loop0 path «end» slash ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold local_gate.plan.decide.is_prod_rust_loop0
  apply loop.spec_decr_nat (fun (s : Std.Usize) => «end».val - s.val)
    (fun (s : Std.Usize) => s.val ≤ «end».val)
  · intro s hs'
    unfold local_gate.plan.decide.is_prod_rust_loop0.body
    step*
  · exact hs

@[step]
theorem is_prod_rust_loop1_spec (path : Slice Std.U8) («end» slash : Std.Usize)
    (_he : «end».val ≤ path.length) (hs : slash.val ≤ «end».val) :
    local_gate.plan.decide.is_prod_rust_loop1 path «end» slash ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold local_gate.plan.decide.is_prod_rust_loop1
  apply loop.spec_decr_nat (fun (s : Std.Usize) => «end».val - s.val)
    (fun (s : Std.Usize) => s.val ≤ «end».val)
  · intro s hs'
    unfold local_gate.plan.decide.is_prod_rust_loop1.body
    step*
  · exact hs

@[step]
theorem is_prod_rust_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.plan.decide.is_prod_rust path start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.is_prod_rust
  step*

@[step]
theorem is_quint_relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.plan.decide.is_quint_relevant path start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.is_quint_relevant
  step*

@[step]
theorem is_lean_relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.plan.decide.is_lean_relevant path start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.is_lean_relevant
  step*

@[step]
theorem is_veil_relevant_spec (path : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.plan.decide.is_veil_relevant path start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.is_veil_relevant
  step*

@[step]
theorem plan_decide_loop_spec (changed : Slice Std.U8) (qr lr vr pr : Bool) (start : Std.Usize)
    (hs : start.val ≤ changed.length) :
    local_gate.plan.decide.decide_loop changed qr lr vr pr start ⦃ _ => True ⦄ := by
  unfold local_gate.plan.decide.decide_loop
  apply loop.spec_decr_nat (fun (p : Bool × Bool × Bool × Bool × Std.Usize) => changed.length - p.2.2.2.2.val)
    (fun (p : Bool × Bool × Bool × Bool × Std.Usize) => p.2.2.2.2.val ≤ changed.length)
  · rintro ⟨q, l, v, pr', s⟩ hs'
    unfold local_gate.plan.decide.decide_loop.body
    step*
    repeat (first | step | split | exact ⟨by scalar_tac, by scalar_tac⟩ | simp)
  · exact hs

/-- `--pre-push` では重いフェーズ（`rust_fast`・`quint_verify`・`lean_build`・`veil`）を走らせない。

Quint: `models/tooling/local_gate.qnt` の `prePushSkipsHeavyPhases` -/
theorem prePushSkipsHeavyPhases (changed : Slice Std.U8) (run_all : Bool) :
    local_gate.plan.decide.decide changed run_all true ⦃ p =>
      p.rust_fast = false ∧ p.quint_verify = false ∧ p.lean_build = false ∧ p.veil = false ⦄ := by
  unfold local_gate.plan.decide.decide
  step as ⟨ qr, lr, vr, pr ⟩
  cases run_all <;> simp

/-- 通常モード（`pre_push = false`）では `rust_fast` を必ず走らせる。

Quint: `models/tooling/local_gate.qnt` の `fullModeAlwaysRunsRustFast` -/
theorem fullModeAlwaysRunsRustFast (changed : Slice Std.U8) (run_all : Bool) :
    local_gate.plan.decide.decide changed run_all false ⦃ p => p.rust_fast = true ⦄ := by
  unfold local_gate.plan.decide.decide
  step as ⟨ qr, lr, vr, pr ⟩
  cases run_all <;> simp

/-- `Plan::needs_formal_tools` は panic せず、形式検証フェーズのどれかが有効なときだけ `true` を返す。 -/
theorem needs_formal_tools_spec (p : Plan) :
    Plan.needs_formal_tools p ⦃ b =>
      b = true ↔ (p.quint_check = true ∨ p.mbt = true ∨ p.quint_verify = true ∨
        p.lean_check_generated = true ∨ p.lean_build = true ∨ p.veil = true) ⦄ := by
  unfold Plan.needs_formal_tools
  obtain ⟨rf, qc, mbt, qv, lcg, lb, v, fe⟩ := p
  cases qc <;> cases mbt <;> cases qv <;> cases lcg <;> cases lb <;> cases v <;> simp

/-! ### `Lean 対象外` パーサと `val invariant` 予約語検査の無 panic 証明 -/

@[step]
theorem parse_is_space_spec (byte : Std.U8) :
    local_gate.evidence.parse.is_space byte ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.is_space
  step*

@[step]
theorem trim_loop0_spec (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (_he : «end».val ≤ bytes.length) (hs : start.val ≤ «end».val) :
    local_gate.evidence.parse.trim_loop0 bytes start «end» ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold local_gate.evidence.parse.trim_loop0
  apply loop.spec_decr_nat (fun (s : Std.Usize) => «end».val - s.val)
    (fun (s : Std.Usize) => s.val ≤ «end».val)
  · intro s hs'
    unfold local_gate.evidence.parse.trim_loop0.body
    step*
  · exact hs

@[step]
theorem trim_loop1_spec (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.trim_loop1 bytes start «end» ⦃ r => start.val ≤ r.val ∧ r.val ≤ «end».val ⦄ := by
  unfold local_gate.evidence.parse.trim_loop1
  apply loop.spec_decr_nat (fun (e : Std.Usize) => e.val - start.val)
    (fun (e : Std.Usize) => start.val ≤ e.val ∧ e.val ≤ «end».val)
  · rintro e ⟨hse, heb⟩
    unfold local_gate.evidence.parse.trim_loop1.body
    step*
  · exact ⟨hs, le_refl _⟩

@[step]
theorem trim_spec (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.trim bytes start «end» ⦃ r =>
      r.1.val ≤ r.2.val ∧ r.2.val ≤ «end».val ∧ r.2.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.parse.trim
  step*

@[step]
theorem strip_backticks_spec (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.strip_backticks bytes start «end» ⦃ r => r.1.val ≤ r.2.val ∧ r.2.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.parse.strip_backticks
  step*

@[step]
theorem slice_eq_loop_spec (bytes : Slice Std.U8) (start : Std.Usize) (expected : Slice Std.U8) (i : Std.Usize)
    (_hb : start.val + expected.length ≤ bytes.length) (hi : i.val ≤ expected.length) :
    local_gate.evidence.parse.slice_eq_loop bytes start expected i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_eq_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => expected.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ expected.length)
  · intro idx hidx
    unfold local_gate.evidence.parse.slice_eq_loop.body
    step*
  · exact hi

@[step]
theorem slice_eq_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (expected : Slice Std.U8) :
    local_gate.evidence.parse.slice_eq bytes start «end» expected ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_eq
  step*

@[step]
theorem slice_starts_with_loop_spec (bytes : Slice Std.U8) (start : Std.Usize) (prefix_ : Slice Std.U8) (i : Std.Usize)
    (_hb : start.val + prefix_.length ≤ bytes.length) (hi : i.val ≤ prefix_.length) :
    local_gate.evidence.parse.slice_starts_with_loop bytes start prefix_ i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_starts_with_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => prefix_.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ prefix_.length)
  · intro idx hidx
    unfold local_gate.evidence.parse.slice_starts_with_loop.body
    step*
  · exact hi

@[step]
theorem slice_starts_with_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (prefix_ : Slice Std.U8) :
    local_gate.evidence.parse.slice_starts_with bytes start «end» prefix_ ⦃ b =>
      b = true → start.val + prefix_.length ≤ «end».val ∧ «end».val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.parse.slice_starts_with
  step*

@[step]
theorem slice_ends_with_loop_spec (bytes : Slice Std.U8) (suffix : Slice Std.U8) (base i : Std.Usize)
    (_hb : base.val + suffix.length ≤ bytes.length) (hi : i.val ≤ suffix.length) :
    local_gate.evidence.parse.slice_ends_with_loop bytes suffix base i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_ends_with_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => suffix.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ suffix.length)
  · intro idx hidx
    unfold local_gate.evidence.parse.slice_ends_with_loop.body
    step*
  · exact hi

@[step]
theorem slice_ends_with_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (suffix : Slice Std.U8) :
    local_gate.evidence.parse.slice_ends_with bytes start «end» suffix ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_ends_with
  step*

@[step]
theorem slice_contains_loop_spec (bytes : Slice Std.U8) («end» : Std.Usize) (needle : Slice Std.U8) (pos : Std.Usize)
    (_he : «end».val ≤ bytes.length) (_hn : 0 < needle.length) (hp : pos.val ≤ «end».val) :
    local_gate.evidence.parse.slice_contains_loop bytes «end» needle pos ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_contains_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize) => «end».val + 1 - p.val)
    (fun (p : Std.Usize) => p.val ≤ «end».val)
  · intro p hp'
    unfold local_gate.evidence.parse.slice_contains_loop.body
    step*
    exact ⟨by scalar_tac, by scalar_tac⟩
  · exact hp

@[step]
theorem slice_contains_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (needle : Slice Std.U8) :
    local_gate.evidence.parse.slice_contains bytes start «end» needle ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.slice_contains
  step*

@[step]
theorem find_byte_loop_spec (bytes : Slice Std.U8) («end» : Std.Usize) (target : Std.U8) (i : Std.Usize)
    (_he : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    local_gate.evidence.parse.find_byte_loop bytes «end» target i ⦃ r =>
      ∀ pos, r = some pos → i.val ≤ pos.val ∧ pos.val < «end».val ⦄ := by
  unfold local_gate.evidence.parse.find_byte_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => «end».val - idx.val)
    (fun (idx : Std.Usize) => i.val ≤ idx.val ∧ idx.val ≤ «end».val)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.parse.find_byte_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

@[step]
theorem find_byte_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (target : Std.U8)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.find_byte bytes start «end» target ⦃ r =>
      ∀ pos, r = some pos → start.val ≤ pos.val ∧ pos.val < «end».val ⦄ := by
  unfold local_gate.evidence.parse.find_byte
  exact find_byte_loop_spec bytes «end» target start he hs

@[step]
theorem rfind_byte_loop_spec (bytes : Slice Std.U8) (start : Std.Usize) (target : Std.U8) (i : Std.Usize)
    (hs : start.val ≤ i.val) (hi : i.val ≤ bytes.length) :
    local_gate.evidence.parse.rfind_byte_loop bytes start target i ⦃ r =>
      ∀ pos, r = some pos → start.val ≤ pos.val ∧ pos.val < i.val ⦄ := by
  unfold local_gate.evidence.parse.rfind_byte_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => idx.val - start.val)
    (fun (idx : Std.Usize) => start.val ≤ idx.val ∧ idx.val ≤ i.val)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.parse.rfind_byte_loop.body
    step*
  · exact ⟨hs, le_refl _⟩

@[step]
theorem rfind_byte_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (target : Std.U8)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.rfind_byte bytes start «end» target ⦃ r =>
      ∀ pos, r = some pos → start.val ≤ pos.val ∧ pos.val < «end».val ⦄ := by
  unfold local_gate.evidence.parse.rfind_byte
  exact rfind_byte_loop_spec bytes start target «end» hs he

@[step]
theorem has_valid_rel_path_bytes_loop_spec (bytes : Slice Std.U8) («end» i : Std.Usize)
    (_he : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    local_gate.evidence.parse.has_valid_rel_path_bytes_loop bytes «end» i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.has_valid_rel_path_bytes_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => «end».val - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ «end».val)
  · intro idx hidx
    unfold local_gate.evidence.parse.has_valid_rel_path_bytes_loop.body
    step*
  · exact hi

@[step]
theorem has_valid_rel_path_bytes_spec (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ bytes.length) :
    local_gate.evidence.parse.has_valid_rel_path_bytes bytes start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.has_valid_rel_path_bytes
  exact has_valid_rel_path_bytes_loop_spec bytes «end» start he hs

@[step]
theorem is_valid_rel_path_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.evidence.parse.is_valid_rel_path bytes start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.is_valid_rel_path
  step*

@[step]
theorem is_positive_line_number_loop_spec (bytes : Slice Std.U8) («end» : Std.Usize) (hnz : Bool) (i : Std.Usize)
    (_he : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    local_gate.evidence.parse.is_positive_line_number_loop bytes «end» hnz i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.is_positive_line_number_loop
  apply loop.spec_decr_nat (fun (p : Bool × Std.Usize) => «end».val - p.2.val)
    (fun (p : Bool × Std.Usize) => p.2.val ≤ «end».val)
  · rintro ⟨b, idx⟩ hidx
    unfold local_gate.evidence.parse.is_positive_line_number_loop.body
    step*
    split <;> step*
  · exact hi

@[step]
theorem is_positive_line_number_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.evidence.parse.is_positive_line_number bytes start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.is_positive_line_number
  step*

@[step]
theorem is_placeholder_reason_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    local_gate.evidence.parse.is_placeholder_reason bytes start «end» ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.is_placeholder_reason
  step*

@[step]
theorem strip_bullet_spec (line : Slice Std.U8) (start «end» : Std.Usize)
    (hs : start.val ≤ «end».val) (he : «end».val ≤ line.length) :
    local_gate.evidence.parse.strip_bullet line start «end» ⦃ r => r.val ≤ «end».val ⦄ := by
  unfold local_gate.evidence.parse.strip_bullet
  step*

@[step]
theorem parse_category_spec (line : Slice Std.U8) (cat_s cat_e : Std.Usize) :
    local_gate.evidence.parse.parse_category line cat_s cat_e ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.parse_category
  step*

/-- `parse_exemption_line` はどのバイト列でも panic しない。 -/
theorem parse_exemption_line_no_panic (line : Slice Std.U8) :
    local_gate.evidence.parse.parse_exemption_line line ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.parse.parse_exemption_line
  step*

@[step]
theorem reserved_is_ident_byte_spec (byte : Std.U8) :
    local_gate.evidence.reserved.is_ident_byte byte ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.is_ident_byte
  step*

@[step]
theorem reserved_is_ws_spec (byte : Std.U8) :
    local_gate.evidence.reserved.is_ws byte ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.is_ws
  step*

@[step]
theorem reserved_is_boundary_before_spec (bytes : Slice Std.U8) (i : Std.Usize)
    (_h : i.val ≤ bytes.length) :
    local_gate.evidence.reserved.is_boundary_before bytes i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.is_boundary_before
  step*

@[step]
theorem reserved_match_word_loop_spec (bytes : Slice Std.U8) (start : Std.Usize) (word : Slice Std.U8) (i : Std.Usize)
    (_hb : start.val + word.length ≤ bytes.length) (hi : i.val ≤ word.length) :
    local_gate.evidence.reserved.match_word_loop bytes start word i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.match_word_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => word.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ word.length)
  · intro idx hidx
    unfold local_gate.evidence.reserved.match_word_loop.body
    step*
  · exact hi

@[step]
theorem reserved_match_word_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (word : Slice Std.U8)
    (_he : «end».val ≤ bytes.length) :
    local_gate.evidence.reserved.match_word bytes start «end» word ⦃ b =>
      b = true → start.val + word.length ≤ «end».val ⦄ := by
  unfold local_gate.evidence.reserved.match_word
  step*

@[step]
theorem reserved_skip_ws_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    local_gate.evidence.reserved.skip_ws bytes i ⦃ r => i.val ≤ r.val ∧ r.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.reserved.skip_ws local_gate.evidence.reserved.skip_ws_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => bytes.length - idx.val)
    (fun (idx : Std.Usize) => i.val ≤ idx.val ∧ idx.val ≤ bytes.length)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.reserved.skip_ws_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

@[step]
theorem reserved_skip_line_comment_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    local_gate.evidence.reserved.skip_line_comment bytes i ⦃ r => i.val ≤ r.val ∧ r.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.reserved.skip_line_comment local_gate.evidence.reserved.skip_line_comment_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => bytes.length - idx.val)
    (fun (idx : Std.Usize) => i.val ≤ idx.val ∧ idx.val ≤ bytes.length)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.reserved.skip_line_comment_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

@[step]
theorem reserved_skip_block_comment_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    local_gate.evidence.reserved.skip_block_comment bytes i ⦃ r => i.val ≤ r.val ∧ r.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.reserved.skip_block_comment local_gate.evidence.reserved.skip_block_comment_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => bytes.length - idx.val)
    (fun (idx : Std.Usize) => i.val ≤ idx.val ∧ idx.val ≤ bytes.length)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.reserved.skip_block_comment_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

@[step]
theorem reserved_skip_string_spec (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    local_gate.evidence.reserved.skip_string bytes i ⦃ r => i.val ≤ r.val ∧ r.val ≤ bytes.length ⦄ := by
  unfold local_gate.evidence.reserved.skip_string local_gate.evidence.reserved.skip_string_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => bytes.length - idx.val)
    (fun (idx : Std.Usize) => i.val ≤ idx.val ∧ idx.val ≤ bytes.length)
  · rintro idx ⟨hlo, hhi⟩
    unfold local_gate.evidence.reserved.skip_string_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

@[step]
theorem reserved_matches_val_invariant_at_spec (source : Slice Std.U8) (i : Std.Usize)
    (_hi : i.val ≤ source.length) :
    local_gate.evidence.reserved.matches_val_invariant_at source i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.matches_val_invariant_at
  step*

/-- `has_reserved_val_invariant` はどの Quint ソースバイト列でも panic しない。 -/
theorem has_reserved_val_invariant_no_panic (source : Slice Std.U8) :
    local_gate.evidence.reserved.has_reserved_val_invariant source ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.reserved.has_reserved_val_invariant
  unfold local_gate.evidence.reserved.has_reserved_val_invariant_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => source.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ source.length)
  · intro idx hidx
    unfold local_gate.evidence.reserved.has_reserved_val_invariant_loop.body
    step*
  · simp

/-! ### `--since` UTC タイムスタンプ比較（`local_gate::evidence::since`） -/

@[step]
theorem since_is_digit_spec (b : Std.U8) :
    local_gate.evidence.since.is_digit b ⦃ r => r = true → 48 ≤ b.val ∧ b.val ≤ 57 ⦄ := by
  unfold local_gate.evidence.since.is_digit
  step*

@[step]
theorem since_two_digits_spec (bytes : Slice Std.U8) (i : Std.Usize)
    (hi0 : i.val < bytes.val.length) (hi1 : i.val + 1 < bytes.val.length)
    (_h0 : 48 ≤ bytes.val[i.val].val ∧ bytes.val[i.val].val ≤ 57)
    (_h1 : 48 ≤ bytes.val[i.val + 1].val ∧ bytes.val[i.val + 1].val ≤ 57) :
    local_gate.evidence.since.two_digits bytes i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.two_digits
  step*

@[step]
theorem since_four_digits_spec (bytes : Slice Std.U8) (i : Std.Usize)
    (hi0 : i.val < bytes.val.length) (hi1 : i.val + 1 < bytes.val.length)
    (hi2 : i.val + 2 < bytes.val.length) (hi3 : i.val + 3 < bytes.val.length)
    (_h0 : 48 ≤ bytes.val[i.val].val ∧ bytes.val[i.val].val ≤ 57)
    (_h1 : 48 ≤ bytes.val[i.val + 1].val ∧ bytes.val[i.val + 1].val ≤ 57)
    (_h2 : 48 ≤ bytes.val[i.val + 2].val ∧ bytes.val[i.val + 2].val ≤ 57)
    (_h3 : 48 ≤ bytes.val[i.val + 3].val ∧ bytes.val[i.val + 3].val ≤ 57) :
    local_gate.evidence.since.four_digits bytes i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.four_digits
  step*

@[step]
theorem since_is_leap_year_spec (year : Std.U16) :
    local_gate.evidence.since.is_leap_year year ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.is_leap_year
  step*

@[step]
theorem since_days_in_month_spec (year : Std.U16) (month : Std.U8) :
    local_gate.evidence.since.days_in_month year month ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.days_in_month
  split
  case h_12 => step*
  all_goals simp only [WP.spec_ok]

@[step]
theorem is_rfc3339_utc_spec (bytes : Slice Std.U8) :
    local_gate.evidence.since.is_rfc3339_utc bytes ⦃ b => b = true → bytes.length = 20 ⦄ := by
  unfold local_gate.evidence.since.is_rfc3339_utc
  simp only [local_gate.evidence.since.TIMESTAMP_LEN]
  step*

@[step]
theorem check_since_loop_spec (created_at since : Slice Std.U8) (i : Std.Usize)
    (_hc : created_at.length = 20) (_hs : since.length = 20) (hi : i.val ≤ 20) :
    local_gate.evidence.since.check_since_loop created_at since i ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.check_since_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => 20 - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ 20)
  · intro idx hidx
    unfold local_gate.evidence.since.check_since_loop.body
    simp only [local_gate.evidence.since.TIMESTAMP_LEN]
    step*
  · exact hi

/-- `check_since` はどのバイト列でも panic しない。 -/
theorem check_since_no_panic (created_at since : Slice Std.U8) :
    local_gate.evidence.since.check_since created_at since ⦃ _ => True ⦄ := by
  unfold local_gate.evidence.since.check_since
  step*

/-! ### Lean 公理監査（`local_gate::lean_audit`） -/

open local_gate.lean_audit.axiom_kind local_gate.lean_audit.input local_gate.lean_audit.outcome

@[step]
theorem audit_bytes_eq_loop_spec (a b : Slice Std.U8) (i : Std.Usize)
    (_hlen : a.length = b.length) (hi : i.val ≤ a.length) :
    local_gate.lean_audit.classify.bytes_eq_loop a b i ⦃ _ => True ⦄ := by
  unfold local_gate.lean_audit.classify.bytes_eq_loop
  apply loop.spec_decr_nat (fun (idx : Std.Usize) => a.length - idx.val)
    (fun (idx : Std.Usize) => idx.val ≤ a.length)
  · intro idx hidx
    unfold local_gate.lean_audit.classify.bytes_eq_loop.body
    step*
  · exact hi

@[step]
theorem audit_bytes_eq_spec (a b : Slice Std.U8) :
    local_gate.lean_audit.classify.bytes_eq a b ⦃ _ => True ⦄ := by
  unfold local_gate.lean_audit.classify.bytes_eq
  step*

/-- `classify_axiom` はどの公理名バイト列でも panic しない。 -/
theorem classify_axiom_no_panic (ax : Slice Std.U8) :
    local_gate.lean_audit.classify.classify_axiom ax ⦃ _ => True ⦄ := by
  unfold local_gate.lean_audit.classify.classify_axiom
  step*

/-- `sorryAx` とコンパイラ信頼公理はホワイトリストがあっても絶対に許可しない。

Quint: `models/tooling/local_gate.qnt` の `sorryAndCompilerTrustNeverAllowed` -/
theorem sorryAndCompilerTrustNeverAllowed (kind : AxiomKind) (allowlisted : Bool)
    (h : kind = .Sorry ∨ kind = .CompilerTrust) :
    local_gate.lean_audit.classify.is_axiom_allowed kind allowlisted ⦃ r => r = false ⦄ := by
  unfold local_gate.lean_audit.classify.is_axiom_allowed
  rcases h with rfl | rfl <;> simp

/-- Lean 監査が通るのは、解析エラーがなく、1 件以上の定理を検査し、禁止公理がすべて 0 件のときだけ。

Quint: `models/tooling/local_gate.qnt` の `leanAuditPassedRequiresCleanTheorems` -/
theorem leanAuditPassedRequiresCleanTheorems (input : LeanAuditInput) :
    local_gate.lean_audit.decide.decide input ⦃ r =>
      r = .Passed →
        input.parse_error = false ∧
        0 < input.checked_theorems.val ∧
        input.sorry_count.val = 0 ∧
        input.compiler_trust_count.val = 0 ∧
        input.disallowed_custom_count.val = 0 ⦄ := by
  unfold local_gate.lean_audit.decide.decide
  obtain ⟨thms, sorry_, comp, custom, perr⟩ := input
  cases perr
  · simp only [Bool.false_eq_true, ↓reduceIte]
    split
    · simp
    · split
      · simp
      · split
        · simp
        · split
          · simp
          · simp only [WP.spec_ok, forall_const]
            refine ⟨trivial, ?_, ?_, ?_, ?_⟩ <;> scalar_tac
  · simp

end fraktory_tool_decision.LocalGate
