import FraktoryVerification.Generated.FraktoryToolDecision
open Aeneas Aeneas.Std Result

/-!
要求トレーサビリティ検査（`fraktory_tool_decision::req_trace`）の証明。

翻訳元の Quint モデルは `models/tooling/req_trace.qnt` で、中核判定の定理名は
対応する不変条件の名前に合わせる。`sorry`・独自公理・`omega`・`simp_all` は一切使わず、
標準 3 公理のみで証明する。

| Quint の不変条件 | 定理 |
| --- | --- |
| `unknownArtifactAlwaysRejected` | `unknownArtifactAlwaysRejected` |
| `utestSiteRequiresRunningAndCompiled` | `utestSiteRequiresRunningAndCompiled` |
| `tagSiteValidIffAllChecksPass` | `tagSiteValidIffAllChecksPass` |
| `orphanedAndUnwantedTakePrecedenceOverDraft` | `orphanedAndUnwantedTakePrecedenceOverDraft` |
| `draftTargetNeverCovers` | `draftTargetNeverCovers` |
| `tagTargetCoversIffApprovedMatchedNeeded` | `tagTargetCoversIffApprovedMatchedNeeded` |
| `draftRequirementNeverUncovered` | `draftRequirementNeverUncovered` |
| `approvedNeededRequiresCoverage` | `approvedNeededRequiresCoverage` |
| `pendingSectionAlwaysDefect` | `pendingSectionAlwaysDefect` |
| `requiredSectionNeedsCitation` | `requiredSectionNeedsCitation` |
| `nonRequiredSectionNeedsReason` | `nonRequiredSectionNeedsReason` |
| `runningTestForbidsSkipAndConditional` | `runningTestForbidsSkipAndConditional` |
-/

namespace fraktory_tool_decision.ReqTrace

open req_trace.artifact_kind
open req_trace.ears_report
open req_trace.ears_type
open req_trace.requirement_coverage_verdict
open req_trace.requirement_id_span
open req_trace.requirement_status
open req_trace.section_coverage_verdict
open req_trace.section_handling
open req_trace.tag_site_input
open req_trace.tag_site_verdict
open req_trace.tag_span
open req_trace.tag_target_input
open req_trace.tag_target_verdict
open req_trace.test_attributes_input

/-! ### バイト列補助関数の仕様と無 panic 証明 -/

private theorem take_succ_of_lt {α : Type} (l : List α) (n : Nat) (h : n < l.length) :
    l.take (n + 1) = l.take n ++ [l[n]] := by
  rw [List.take_add_one, List.getElem?_eq_getElem h]
  rfl

private theorem equal_loop_spec (left right : Slice Std.U8) (index : Std.Usize)
    (hlen : left.length = right.length) (h : index.val ≤ left.length)
    (hpre : left.val.take index.val = right.val.take index.val) :
    req_trace.bytes.equal_loop left right index ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold req_trace.bytes.equal_loop
  apply loop.spec_decr_nat (fun (i : Std.Usize) => left.length - i.val)
    (fun (i : Std.Usize) => i.val ≤ left.length ∧ left.val.take i.val = right.val.take i.val)
  · rintro i ⟨hi, hipre⟩
    unfold req_trace.bytes.equal_loop.body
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
          rw [hi', take_succ_of_lt _ _ (by scalar_tac), take_succ_of_lt _ _ (by scalar_tac),
            hipre, ← hx, ← hy, hxy']
        refine ⟨by scalar_tac, hti, by scalar_tac⟩
    · rename_i hge
      have hil : i.val = left.length := by scalar_tac
      simp only [WP.spec_ok, true_iff]
      have e := hipre
      rw [hil, List.take_of_length_le (le_of_eq rfl), hlen, List.take_of_length_le (le_of_eq rfl)] at e
      exact e
  · exact ⟨h, hpre⟩

/-- `req_trace::bytes::equal` は panic せず、2 つのバイト列が等しいときだけ `true` を返す。 -/
@[step]
theorem equal_spec (left right : Slice Std.U8) :
    req_trace.bytes.equal left right ⦃ r => r = true ↔ left.val = right.val ⦄ := by
  unfold req_trace.bytes.equal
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
    exact equal_loop_spec left right 0#usize hlen (by simp) (by simp)

private theorem matches_at_loop_spec (haystack : Slice Std.U8) (offset : Std.Usize) (needle : Slice Std.U8)
    (i : Std.Usize) (hbound : offset.val + needle.length ≤ haystack.length) (hi : i.val ≤ needle.length) :
    req_trace.bytes.matches_at_loop haystack offset needle i ⦃ _ => True ⦄ := by
  unfold req_trace.bytes.matches_at_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => needle.length - k.val)
    (fun (k : Std.Usize) => k.val ≤ needle.length)
  · intro k hk
    unfold req_trace.bytes.matches_at_loop.body
    step*
  · exact hi

/-- `req_trace::bytes::matches_at` はどの入力でも panic しない。 -/
@[step]
theorem matches_at_no_panic (haystack : Slice Std.U8) (offset : Std.Usize) (needle : Slice Std.U8) :
    req_trace.bytes.matches_at haystack offset needle ⦃ _ => True ⦄ := by
  unfold req_trace.bytes.matches_at
  step*
  exact matches_at_loop_spec haystack offset needle 0#usize (by scalar_tac) (by simp)

/-- `req_trace::bytes::ends_with_range` はどの入力でも panic しない。 -/
@[step]
theorem ends_with_range_no_panic (haystack : Slice Std.U8) (start «end» : Std.Usize) (suffix : Slice Std.U8) :
    req_trace.bytes.ends_with_range haystack start «end» suffix ⦃ _ => True ⦄ := by
  unfold req_trace.bytes.ends_with_range
  step*

private theorem is_ascii_lowercase_no_panic (b : Std.U8) :
    req_trace.bytes.is_ascii_lowercase b ⦃ _ => True ⦄ := by
  unfold req_trace.bytes.is_ascii_lowercase
  step*

private theorem is_ascii_uppercase_no_panic (b : Std.U8) :
    req_trace.bytes.is_ascii_uppercase b ⦃ _ => True ⦄ := by
  unfold req_trace.bytes.is_ascii_uppercase
  step*

private theorem is_ascii_digit_spec (b : Std.U8) :
    req_trace.bytes.is_ascii_digit b ⦃ r => r = true ↔ 48 ≤ b.val ∧ b.val ≤ 57 ⦄ := by
  unfold req_trace.bytes.is_ascii_digit
  step*

attribute [step] is_ascii_lowercase_no_panic is_ascii_uppercase_no_panic is_ascii_digit_spec

/-! ### 判定結果ヘルパメソッドの仕様 -/

/-- `TagSiteVerdict::is_valid` は `Valid` のときだけ `true` を返す。 -/
@[step]
theorem tag_site_verdict_is_valid_spec (v : TagSiteVerdict) :
    TagSiteVerdict.is_valid v ⦃ b => b = true ↔ v = .Valid ⦄ := by
  cases v <;> simp [TagSiteVerdict.is_valid]

/-- `TagTargetVerdict::covers` は `Covers` のときだけ `true` を返す。 -/
@[step]
theorem tag_target_verdict_covers_spec (v : TagTargetVerdict) :
    TagTargetVerdict.covers v ⦃ b => b = true ↔ v = .Covers ⦄ := by
  cases v <;> simp [TagTargetVerdict.covers]

/-- `RequirementCoverageVerdict::is_defect` は `Uncovered` のときだけ `true` を返す。 -/
@[step]
theorem req_cov_verdict_is_defect_spec (v : RequirementCoverageVerdict) :
    RequirementCoverageVerdict.is_defect v ⦃ b => b = true ↔ v = .Uncovered ⦄ := by
  cases v <;> simp [RequirementCoverageVerdict.is_defect]

/-- `SectionHandling::requires_reason` は `Required` 以外のときだけ `true` を返す。 -/
@[step]
theorem section_handling_requires_reason_spec (h : SectionHandling) :
    SectionHandling.requires_reason h ⦃ b => b = true ↔ h ≠ .Required ⦄ := by
  cases h <;> simp [SectionHandling.requires_reason]

/-- `SectionCoverageVerdict::is_defect` は `Ok` 以外のときだけ `true` を返す。 -/
@[step]
theorem section_coverage_verdict_is_defect_spec (v : SectionCoverageVerdict) :
    SectionCoverageVerdict.is_defect v ⦃ b => b = true ↔ v ≠ .Ok ⦄ := by
  cases v <;> simp [SectionCoverageVerdict.is_defect]

/-- `EarsReport::is_valid` は 4 つの問題フラグすべてが `false` のときだけ `true` を返す。 -/
@[step]
theorem ears_report_is_valid_spec (r : EarsReport) :
    EarsReport.is_valid r ⦃ b =>
      b = true ↔
        r.not_one_sentence = false ∧ r.not_shall = false ∧
        r.parenthetical = false ∧ r.opening_mismatch = false ⦄ := by
  unfold EarsReport.is_valid
  obtain ⟨fs, nos, nsh, par, opm⟩ := r
  cases nos <;> cases nsh <;> cases par <;> cases opm <;> simp

/-! ### Quint 不変条件に対応する中核判定定理 -/

/-- 未知の成果物種別のタグは必ず `UnknownType` で拒否される。

Quint: `models/tooling/req_trace.qnt` の `unknownArtifactAlwaysRejected` -/
theorem unknownArtifactAlwaysRejected (input : TagSiteInput) (h : input.artifact = none) :
    req_trace.decide.decide_tag_site input ⦃ v => v = .UnknownType ⦄ := by
  unfold req_trace.decide.decide_tag_site
  simp [h]

/-- `utest` タグが `Valid` になるには、配置・コメント・実行テスト・テストターゲット組込みのすべてが真でなければならない。

Quint: `models/tooling/req_trace.qnt` の `utestSiteRequiresRunningAndCompiled` -/
theorem utestSiteRequiresRunningAndCompiled (input : TagSiteInput)
    (h : input.artifact = some .Utest) :
    req_trace.decide.decide_tag_site input ⦃ v =>
      v = .Valid →
        input.path_admitted = true ∧ input.in_comment = true ∧
        input.on_running_test = true ∧ input.compiled_by_test_target = true ⦄ := by
  unfold req_trace.decide.decide_tag_site
  obtain ⟨art, pa, ic, ort, cbtt⟩ := input
  simp only at h
  subst h
  cases pa <;> cases ic <;> cases ort <;> cases cbtt <;> simp

/-- タグ配置判定が `Valid` を返すことと、すべての配置・構文条件を満たすことは同値。

Quint: `models/tooling/req_trace.qnt` の `tagSiteValidIffAllChecksPass` -/
theorem tagSiteValidIffAllChecksPass (input : TagSiteInput) :
    req_trace.decide.decide_tag_site input ⦃ v =>
      v = .Valid ↔
        input.artifact ≠ none ∧ input.path_admitted = true ∧ input.in_comment = true ∧
        (input.artifact ≠ some .Utest ∨ (input.on_running_test = true ∧ input.compiled_by_test_target = true)) ⦄ := by
  unfold req_trace.decide.decide_tag_site
  obtain ⟨art, pa, ic, ort, cbtt⟩ := input
  cases art with
  | none => simp
  | some k =>
    cases k <;> cases pa <;> cases ic <;> cases ort <;> cases cbtt <;> simp

/-- タグ照合では欠落・版不一致・Needs 不一致が `DraftTarget` より優先される。

Quint: `models/tooling/req_trace.qnt` の `orphanedAndUnwantedTakePrecedenceOverDraft` -/
theorem orphanedAndUnwantedTakePrecedenceOverDraft (input : TagTargetInput) :
    req_trace.decide.decide_tag_target input ⦃ v =>
      (input.requirement_found = false → v = .OrphanedMissing) ∧
      (input.requirement_found = true ∧ input.requirement_revision ≠ input.tag_revision →
        v = .OrphanedRevisionMismatch) ∧
      (input.requirement_found = true ∧ input.requirement_revision = input.tag_revision ∧
        input.requirement_needs_type = false → v = .Unwanted) ⦄ := by
  unfold req_trace.decide.decide_tag_target
  obtain ⟨found, rrev, trev, needs, st⟩ := input
  cases found
  · simp
  · by_cases hrev : rrev = trev
    · cases needs
      · simp [hrev]
      · cases st <;> simp [hrev]
    · simp [hrev]

/-- `Draft` 要求を指すタグは絶対に `Covers` にならない。

Quint: `models/tooling/req_trace.qnt` の `draftTargetNeverCovers` -/
theorem draftTargetNeverCovers (input : TagTargetInput) (hd : input.requirement_status = .Draft) :
    req_trace.decide.decide_tag_target input ⦃ v => v ≠ .Covers ⦄ := by
  unfold req_trace.decide.decide_tag_target
  obtain ⟨found, rrev, trev, needs, st⟩ := input
  simp only at hd
  subst hd
  cases found
  · simp
  · by_cases hrev : rrev = trev
    · cases needs <;> simp [hrev]
    · simp [hrev]

/-- タグ照合が `Covers` を返すのは、要求が存在し・版が一致し・Needs に含まれ・`Approved` のときだけ。

Quint: `models/tooling/req_trace.qnt` の `tagTargetCoversIffApprovedMatchedNeeded` -/
theorem tagTargetCoversIffApprovedMatchedNeeded (input : TagTargetInput) :
    req_trace.decide.decide_tag_target input ⦃ v =>
      v = .Covers ↔
        input.requirement_found = true ∧
        input.requirement_revision = input.tag_revision ∧
        input.requirement_needs_type = true ∧
        input.requirement_status = .Approved ⦄ := by
  unfold req_trace.decide.decide_tag_target
  obtain ⟨found, rrev, trev, needs, st⟩ := input
  cases found
  · simp
  · by_cases hrev : rrev = trev
    · cases needs
      · simp [hrev]
      · cases st <;> simp [hrev]
    · simp [hrev]

/-- `Draft` 要求はカバレッジ検査で `DraftSkipped` となり未覆い欠陥にしない。

Quint: `models/tooling/req_trace.qnt` の `draftRequirementNeverUncovered` -/
theorem draftRequirementNeverUncovered (needed covered : Bool) :
    req_trace.decide.decide_requirement_coverage .Draft needed covered ⦃ v => v = .DraftSkipped ⦄ := by
  unfold req_trace.decide.decide_requirement_coverage
  simp

/-- `Uncovered` を返すことと、`Approved`・必要・未覆いであることは同値。

Quint: `models/tooling/req_trace.qnt` の `approvedNeededRequiresCoverage` -/
theorem approvedNeededRequiresCoverage (status : RequirementStatus) (needed covered : Bool) :
    req_trace.decide.decide_requirement_coverage status needed covered ⦃ v =>
      v = .Uncovered ↔ status = .Approved ∧ needed = true ∧ covered = false ⦄ := by
  unfold req_trace.decide.decide_requirement_coverage
  cases status <;> cases needed <;> cases covered <;> simp

/-- `Pending` な節は出典の有無にかかわらず常に `Pending` 欠陥になる。

Quint: `models/tooling/req_trace.qnt` の `pendingSectionAlwaysDefect` -/
theorem pendingSectionAlwaysDefect (is_cited : Bool) :
    req_trace.decide.decide_section_coverage .Pending is_cited ⦃ v => v = .Pending ⦄ := by
  unfold req_trace.decide.decide_section_coverage
  simp

/-- `UncitedRequired` を返すことと、`Required` かつ未出典であることは同値。

Quint: `models/tooling/req_trace.qnt` の `requiredSectionNeedsCitation` -/
theorem requiredSectionNeedsCitation (handling : SectionHandling) (is_cited : Bool) :
    req_trace.decide.decide_section_coverage handling is_cited ⦃ v =>
      v = .UncitedRequired ↔ handling = .Required ∧ is_cited = false ⦄ := by
  unfold req_trace.decide.decide_section_coverage
  cases handling <;> cases is_cited <;> simp

/-- `Required` 以外の節で理由が空なら必ず理由検査に失敗し、それ以外は通る。

Quint: `models/tooling/req_trace.qnt` の `nonRequiredSectionNeedsReason` -/
theorem nonRequiredSectionNeedsReason (handling : SectionHandling) (reason_empty : Bool) :
    req_trace.decide.decide_section_row_reason_ok handling reason_empty ⦃ ok =>
      ok = false ↔ handling ≠ .Required ∧ reason_empty = true ⦄ := by
  unfold req_trace.decide.decide_section_row_reason_ok
  cases handling <;> cases reason_empty <;> simp [SectionHandling.requires_reason]

/-- 実行テストと認められるのは、条件付きコンテキスト外・テスト属性あり・`ignore`/`cfg`/`cfg_attr` なしのときだけ。

Quint: `models/tooling/req_trace.qnt` の `runningTestForbidsSkipAndConditional` -/
theorem runningTestForbidsSkipAndConditional (input : TestAttributesInput) :
    req_trace.decide.is_running_test input ⦃ runs =>
      runs = true ↔
        input.is_conditional_context = false ∧
        input.has_test_attr = true ∧
        input.has_ignore = false ∧
        input.has_cfg = false ∧
        input.has_cfg_attr = false ⦄ := by
  unfold req_trace.decide.is_running_test
  obtain ⟨cond, test_attr, ign, cfg, cfg_attr⟩ := input
  cases cond <;> cases test_attr <;> cases ign <;> cases cfg <;> cases cfg_attr <;> simp

/-! ### バイト列パーサ・検証器の無 panic および仕様定理 -/

/-- `ArtifactKind::parse_bytes` はどの入力でも panic しない。 -/
@[step]
theorem artifact_kind_parse_bytes_no_panic (bytes : Slice Std.U8) :
    ArtifactKind.parse_bytes bytes ⦃ _ => True ⦄ := by
  unfold ArtifactKind.parse_bytes
  step*

private theorem is_syntax_valid_loop_no_panic (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    ArtifactKind.is_syntax_valid_loop bytes i ⦃ _ => True ⦄ := by
  unfold ArtifactKind.is_syntax_valid_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => bytes.length - k.val)
    (fun (k : Std.Usize) => k.val ≤ bytes.length)
  · intro k hk
    unfold ArtifactKind.is_syntax_valid_loop.body
    step*
  · exact hi

/-- `ArtifactKind::is_syntax_valid` はどの入力でも panic しない。 -/
@[step]
theorem artifact_kind_is_syntax_valid_no_panic (bytes : Slice Std.U8) :
    ArtifactKind.is_syntax_valid bytes ⦃ _ => True ⦄ := by
  unfold ArtifactKind.is_syntax_valid
  step*
  exact is_syntax_valid_loop_no_panic bytes 1#usize (by scalar_tac)

/-- `ArtifactKind::admits_path` はどの入力でも panic しない。 -/
@[step]
theorem artifact_kind_admits_path_no_panic (kind : ArtifactKind) (ext : Slice Std.U8) (hs ht : Bool) :
    ArtifactKind.admits_path kind ext hs ht ⦃ _ => True ⦄ := by
  unfold ArtifactKind.admits_path
  cases kind <;> step*

/-- `RequirementStatus::is_draft_value` はどの入力でも panic しない。 -/
@[step]
theorem requirement_status_is_draft_value_no_panic (bytes : Slice Std.U8) :
    RequirementStatus.is_draft_value bytes ⦃ _ => True ⦄ := by
  unfold RequirementStatus.is_draft_value
  step*

/-- `EarsType::parse_bytes` はどの入力でも panic しない。 -/
@[step]
theorem ears_type_parse_bytes_no_panic (bytes : Slice Std.U8) :
    EarsType.parse_bytes bytes ⦃ _ => True ⦄ := by
  unfold EarsType.parse_bytes
  step*

/-- `SectionHandling::parse_bytes` はどの入力でも panic しない。 -/
@[step]
theorem section_handling_parse_bytes_no_panic (bytes : Slice Std.U8) :
    SectionHandling.parse_bytes bytes ⦃ _ => True ⦄ := by
  unfold SectionHandling.parse_bytes
  step*

private theorem is_valid_section_id_loop_no_panic (bytes : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ bytes.length) :
    req_trace.decide.is_valid_section_id_loop bytes i ⦃ _ => True ⦄ := by
  unfold req_trace.decide.is_valid_section_id_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => bytes.length - k.val)
    (fun (k : Std.Usize) => k.val ≤ bytes.length)
  · intro k hk
    unfold req_trace.decide.is_valid_section_id_loop.body
    step*
  · exact hi

attribute [step] is_valid_section_id_loop_no_panic

/-- `req_trace::decide::is_valid_section_id` はどのバイト列でも panic しない。 -/
@[step]
theorem is_valid_section_id_no_panic (bytes : Slice Std.U8) :
    req_trace.decide.is_valid_section_id bytes ⦃ _ => True ⦄ := by
  unfold req_trace.decide.is_valid_section_id
  step*

private theorem is_name_byte_no_panic (b : Std.U8) :
    req_trace.requirement_id_span.is_name_byte b ⦃ _ => True ⦄ := by
  unfold req_trace.requirement_id_span.is_name_byte
  step*

attribute [step] is_name_byte_no_panic

private theorem find_name_end_loop_spec (bytes : Slice Std.U8) (start «end» sep : Std.Usize)
    (hend : «end».val ≤ bytes.length) (hs : start.val ≤ sep.val) (hsep : sep.val ≤ «end».val) :
    req_trace.requirement_id_span.find_name_end_loop bytes start «end» sep ⦃ r =>
      ∀ e, r = some e → start.val < e.val ∧ e.val < «end».val ⦄ := by
  unfold req_trace.requirement_id_span.find_name_end_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => «end».val - k.val)
    (fun (k : Std.Usize) => start.val ≤ k.val ∧ k.val ≤ «end».val)
  · rintro k ⟨hsk, hke⟩
    unfold req_trace.requirement_id_span.find_name_end_loop.body
    step*
  · exact ⟨hs, hsep⟩

attribute [step] find_name_end_loop_spec

private theorem find_name_end_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    req_trace.requirement_id_span.find_name_end bytes start «end» ⦃ r =>
      ∀ e, r = some e → start.val < e.val ∧ e.val < «end».val ∧ «end».val ≤ bytes.length ⦄ := by
  unfold req_trace.requirement_id_span.find_name_end
  step*

attribute [step] find_name_end_spec

private theorem parse_u32_range_loop_no_panic (bytes : Slice Std.U8) («end» : Std.Usize) (acc : Std.U32)
    (i : Std.Usize) (hend : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    req_trace.requirement_id_span.parse_u32_range_loop bytes «end» acc i ⦃ _ => True ⦄ := by
  unfold req_trace.requirement_id_span.parse_u32_range_loop
  apply loop.spec_decr_nat (fun (p : Std.U32 × Std.Usize) => «end».val - p.2.val)
    (fun (p : Std.U32 × Std.Usize) => p.2.val ≤ «end».val)
  · rintro ⟨a, k⟩ hk
    unfold req_trace.requirement_id_span.parse_u32_range_loop.body
    step*
  · exact hi

attribute [step] parse_u32_range_loop_no_panic

private theorem parse_u32_range_no_panic (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    req_trace.requirement_id_span.parse_u32_range bytes start «end» ⦃ _ => True ⦄ := by
  unfold req_trace.requirement_id_span.parse_u32_range
  step*

attribute [step] parse_u32_range_no_panic

/-- `RequirementIdSpan::parse_range` はどの入力でも panic せず、成功時は `name_start = start + 4` かつ有効な範囲を返す。 -/
@[step]
theorem requirement_id_span_parse_range_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    RequirementIdSpan.parse_range bytes start «end» ⦃ r =>
      ∀ span, r = some span →
        span.name_start.val = start.val + 4 ∧ span.name_start.val < span.name_end.val ∧
        span.name_end.val < «end».val ∧ «end».val ≤ bytes.length ⦄ := by
  unfold RequirementIdSpan.parse_range
  step*

/-- `RequirementIdSpan::parse` はどのバイト列でも panic せず、成功時は `name_start = 4` かつ有効な範囲を返す。 -/
@[step]
theorem requirement_id_span_parse_spec (bytes : Slice Std.U8) :
    RequirementIdSpan.parse bytes ⦃ r =>
      ∀ span, r = some span →
        span.name_start.val = 4 ∧ span.name_start.val < span.name_end.val ∧
        span.name_end.val < bytes.length ⦄ := by
  unfold RequirementIdSpan.parse
  step*

private theorem find_last_open_bracket_loop_spec (line : Slice Std.U8) (i : Std.Usize) (hi : i.val ≤ line.length) :
    req_trace.tag_span.find_last_open_bracket_loop line i ⦃ r =>
      ∀ idx, r = some idx → idx.val < i.val ⦄ := by
  unfold req_trace.tag_span.find_last_open_bracket_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => k.val)
    (fun (k : Std.Usize) => k.val ≤ i.val ∧ k.val ≤ line.length)
  · rintro k ⟨hki, hkl⟩
    unfold req_trace.tag_span.find_last_open_bracket_loop.body
    step*
  · exact ⟨le_refl _, hi⟩

attribute [step] find_last_open_bracket_loop_spec

private theorem find_last_open_bracket_spec (line : Slice Std.U8) (limit : Std.Usize) (hl : limit.val ≤ line.length) :
    req_trace.tag_span.find_last_open_bracket line limit ⦃ r =>
      ∀ idx, r = some idx → idx.val < limit.val ⦄ := by
  unfold req_trace.tag_span.find_last_open_bracket
  step*

attribute [step] find_last_open_bracket_spec

private theorem find_close_bracket_loop_spec (line : Slice Std.U8) (start i : Std.Usize)
    (hs : start.val ≤ i.val) (hi : i.val ≤ line.length) :
    req_trace.tag_span.find_close_bracket_loop line i ⦃ r =>
      ∀ idx, r = some idx → start.val ≤ idx.val ∧ idx.val < line.length ⦄ := by
  unfold req_trace.tag_span.find_close_bracket_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => line.length - k.val)
    (fun (k : Std.Usize) => start.val ≤ k.val ∧ k.val ≤ line.length)
  · rintro k ⟨hsk, hkl⟩
    unfold req_trace.tag_span.find_close_bracket_loop.body
    step*
  · exact ⟨hs, hi⟩

attribute [step] find_close_bracket_loop_spec

private theorem find_close_bracket_spec (line : Slice Std.U8) (start : Std.Usize) (hs : start.val ≤ line.length) :
    req_trace.tag_span.find_close_bracket line start ⦃ r =>
      ∀ idx, r = some idx → start.val ≤ idx.val ∧ idx.val < line.length ⦄ := by
  unfold req_trace.tag_span.find_close_bracket
  exact find_close_bracket_loop_spec line start start (le_refl _) hs

attribute [step] find_close_bracket_spec

private theorem is_artifact_syntax_range_loop_no_panic (line : Slice Std.U8) («end» i : Std.Usize)
    (hend : «end».val ≤ line.length) (hi : i.val ≤ «end».val) :
    req_trace.tag_span.is_artifact_syntax_range_loop line «end» i ⦃ _ => True ⦄ := by
  unfold req_trace.tag_span.is_artifact_syntax_range_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => «end».val - k.val)
    (fun (k : Std.Usize) => k.val ≤ «end».val)
  · intro k hk
    unfold req_trace.tag_span.is_artifact_syntax_range_loop.body
    step*
  · exact hi

attribute [step] is_artifact_syntax_range_loop_no_panic

private theorem is_artifact_syntax_range_spec (line : Slice Std.U8) (start «end» : Std.Usize) :
    req_trace.tag_span.is_artifact_syntax_range line start «end» ⦃ ok =>
      ok = true → start.val < «end».val ∧ «end».val ≤ line.length ⦄ := by
  unfold req_trace.tag_span.is_artifact_syntax_range
  step*

attribute [step] is_artifact_syntax_range_spec

/-- `TagSpan::parse` はどのバイト列と位置でも panic せず、成功時は `artifact` と `name` の
各オフセットが非空・順序整合・入力境界内であることを保証する。 -/
@[step]
theorem tag_span_parse_spec (line : Slice Std.U8) (marker : Std.Usize) :
    TagSpan.parse line marker ⦃ r =>
      ∀ span, r = some span →
        span.artifact_start.val < span.artifact_end.val ∧
        span.artifact_end.val + 2 ≤ span.name_start.val ∧
        span.name_start.val < span.name_end.val ∧
        span.name_end.val < line.length ⦄ := by
  unfold TagSpan.parse
  step*

private theorem next_backtick_or_end_loop_spec (bytes : Slice Std.U8) (start limit i : Std.Usize)
    (hlim : limit.val ≤ bytes.length) (hs : start.val ≤ i.val) (hi : i.val ≤ limit.val) :
    req_trace.decide.next_backtick_or_end_loop bytes limit i ⦃ r =>
      start.val ≤ r.val ∧ r.val ≤ limit.val ⦄ := by
  unfold req_trace.decide.next_backtick_or_end_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => limit.val - k.val)
    (fun (k : Std.Usize) => start.val ≤ k.val ∧ k.val ≤ limit.val)
  · rintro k ⟨hsk, hkl⟩
    unfold req_trace.decide.next_backtick_or_end_loop.body
    step*
  · exact ⟨hs, hi⟩

private theorem next_backtick_or_end_spec (bytes : Slice Std.U8) (start limit : Std.Usize)
    (hlim : limit.val ≤ bytes.length) (hs : start.val ≤ limit.val) :
    req_trace.decide.next_backtick_or_end bytes start limit ⦃ r =>
      start.val ≤ r.val ∧ r.val ≤ limit.val ⦄ := by
  unfold req_trace.decide.next_backtick_or_end
  exact next_backtick_or_end_loop_spec bytes start limit start hlim (le_refl _) hs

attribute [step] next_backtick_or_end_spec

private theorem count_full_stops_in_range_loop_no_panic (bytes : Slice Std.U8) («end» count i : Std.Usize)
    (hend : «end».val ≤ bytes.length) (hc : count.val ≤ i.val) (hi : i.val ≤ «end».val) :
    req_trace.decide.count_full_stops_in_range_loop bytes «end» count i ⦃ _ => True ⦄ := by
  unfold req_trace.decide.count_full_stops_in_range_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Std.Usize) => «end».val - p.2.val)
    (fun (p : Std.Usize × Std.Usize) => p.1.val ≤ p.2.val ∧ p.2.val ≤ «end».val)
  · rintro ⟨c, k⟩ ⟨hck, hke⟩
    unfold req_trace.decide.count_full_stops_in_range_loop.body
    step*
    exact ⟨by scalar_tac, by scalar_tac, by scalar_tac⟩
  · exact ⟨hc, hi⟩

attribute [step] count_full_stops_in_range_loop_no_panic

private theorem count_full_stops_in_range_no_panic (bytes : Slice Std.U8) (start «end» : Std.Usize) :
    req_trace.decide.count_full_stops_in_range bytes start «end» ⦃ _ => True ⦄ := by
  unfold req_trace.decide.count_full_stops_in_range
  step*

attribute [step] count_full_stops_in_range_no_panic

private theorem find_in_range_loop_spec (bytes : Slice Std.U8) («end» : Std.Usize) (needle : Slice Std.U8)
    (i : Std.Usize) (hend : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    req_trace.decide.find_in_range_loop bytes «end» needle i ⦃ r =>
      ∀ idx, r = some idx → idx.val < «end».val ⦄ := by
  unfold req_trace.decide.find_in_range_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => «end».val - k.val)
    (fun (k : Std.Usize) => k.val ≤ «end».val)
  · intro k hk
    unfold req_trace.decide.find_in_range_loop.body
    step*
  · exact hi

attribute [step] find_in_range_loop_spec

private theorem find_in_range_spec (bytes : Slice Std.U8) (start «end» : Std.Usize) (needle : Slice Std.U8) :
    req_trace.decide.find_in_range bytes start «end» needle ⦃ r =>
      ∀ idx, r = some idx → idx.val < «end».val ∧ «end».val ≤ bytes.length ⦄ := by
  unfold req_trace.decide.find_in_range
  step*

attribute [step] find_in_range_spec

private theorem has_paren_in_range_loop_no_panic (bytes : Slice Std.U8) («end» i : Std.Usize)
    (hend : «end».val ≤ bytes.length) (hi : i.val ≤ «end».val) :
    req_trace.decide.has_paren_in_range_loop bytes «end» i ⦃ _ => True ⦄ := by
  unfold req_trace.decide.has_paren_in_range_loop
  apply loop.spec_decr_nat (fun (k : Std.Usize) => «end».val - k.val)
    (fun (k : Std.Usize) => k.val ≤ «end».val)
  · intro k hk
    unfold req_trace.decide.has_paren_in_range_loop.body
    step*
  · exact hi

private theorem has_paren_in_range_no_panic (bytes : Slice Std.U8) (start «end» : Std.Usize)
    (hend : «end».val ≤ bytes.length) (hs : start.val ≤ «end».val) :
    req_trace.decide.has_paren_in_range bytes start «end» ⦃ _ => True ⦄ := by
  unfold req_trace.decide.has_paren_in_range
  exact has_paren_in_range_loop_no_panic bytes «end» start hend hs

attribute [step] has_paren_in_range_no_panic

private theorem contains_outside_code_before_loop_no_panic (bytes : Slice Std.U8) (limit : Std.Usize)
    (needle : Slice Std.U8) (pos : Std.Usize) (in_code : Bool)
    (hlim : limit.val ≤ bytes.length) (hpos : pos.val ≤ limit.val) :
    req_trace.decide.contains_outside_code_before_loop bytes limit needle pos in_code ⦃ _ => True ⦄ := by
  unfold req_trace.decide.contains_outside_code_before_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Bool) => limit.val - p.1.val)
    (fun (p : Std.Usize × Bool) => p.1.val ≤ limit.val)
  · rintro ⟨p, ic⟩ hp
    unfold req_trace.decide.contains_outside_code_before_loop.body
    step*
    · exact ⟨by scalar_tac, by scalar_tac⟩
    · exact ⟨by scalar_tac, by scalar_tac⟩
  · exact hpos

private theorem contains_outside_code_before_no_panic (bytes : Slice Std.U8) (limit : Std.Usize)
    (needle : Slice Std.U8) (hlim : limit.val ≤ bytes.length) :
    req_trace.decide.contains_outside_code_before bytes limit needle ⦃ _ => True ⦄ := by
  unfold req_trace.decide.contains_outside_code_before
  exact contains_outside_code_before_loop_no_panic bytes limit needle 0#usize false hlim (by simp)

attribute [step] contains_outside_code_before_no_panic

private theorem find_outside_code_loop_spec (bytes : Slice Std.U8) (needle : Slice Std.U8)
    (pos : Std.Usize) (in_code : Bool) (hpos : pos.val ≤ bytes.length) :
    req_trace.decide.find_outside_code_loop bytes needle pos in_code ⦃ r =>
      ∀ idx, r = some idx → idx.val < bytes.length ⦄ := by
  unfold req_trace.decide.find_outside_code_loop
  apply loop.spec_decr_nat (fun (p : Std.Usize × Bool) => bytes.length - p.1.val)
    (fun (p : Std.Usize × Bool) => p.1.val ≤ bytes.length)
  · rintro ⟨p, ic⟩ hp
    unfold req_trace.decide.find_outside_code_loop.body
    step*
    · exact ⟨by scalar_tac, by scalar_tac⟩
    · exact ⟨by scalar_tac, by scalar_tac⟩
  · exact hpos

private theorem find_outside_code_spec (bytes : Slice Std.U8) (needle : Slice Std.U8) :
    req_trace.decide.find_outside_code bytes needle ⦃ r =>
      ∀ idx, r = some idx → idx.val < bytes.length ⦄ := by
  unfold req_trace.decide.find_outside_code
  exact find_outside_code_loop_spec bytes needle 0#usize false (by simp)

attribute [step] find_outside_code_spec

/-- `req_trace::decide::opens_as_ears` はどのバイト列と EARS 型でも panic しない。 -/
@[step]
theorem opens_as_ears_no_panic (bytes : Slice Std.U8) (ears : EarsType) :
    req_trace.decide.opens_as_ears bytes ears ⦃ _ => True ⦄ := by
  unfold req_trace.decide.opens_as_ears
  step*

private theorem lift_saturating_add_spec (a b : Std.Usize) :
    lift (core.num.Usize.saturating_add a b) ⦃ _ => True ⦄ := by
  simp [lift]

attribute [step] lift_saturating_add_spec

private theorem scan_prose_loop_no_panic (bytes : Slice Std.U8)
    (full_stops : Std.Usize) (parenthetical : Bool) (pos : Std.Usize) (in_code : Bool)
    (last_prose_start : Std.Usize) (hpos : pos.val ≤ bytes.length) :
    req_trace.decide.scan_prose_loop bytes full_stops parenthetical pos in_code last_prose_start ⦃ _ => True ⦄ := by
  unfold req_trace.decide.scan_prose_loop
  apply loop.spec_decr_nat
    (fun (p : Std.Usize × Bool × Std.Usize × Bool × Std.Usize) => bytes.length - p.2.2.1.val)
    (fun (p : Std.Usize × Bool × Std.Usize × Bool × Std.Usize) => p.2.2.1.val ≤ bytes.length)
  · rintro ⟨fs, par, p, ic, lps⟩ hp
    unfold req_trace.decide.scan_prose_loop.body
    step*
    cases ic
    · simp only [Bool.false_eq_true, ↓reduceIte]
      step*
      cases x <;> simp only [Bool.false_eq_true, ↓reduceIte, not_false_eq_true] <;> step* <;>
        exact ⟨by scalar_tac, by scalar_tac⟩
    · simp only [↓reduceIte]
      step*
      exact ⟨by scalar_tac, by scalar_tac⟩
  · exact hpos

attribute [step] scan_prose_loop_no_panic

private theorem scan_prose_no_panic (bytes : Slice Std.U8) :
    req_trace.decide.scan_prose bytes ⦃ _ => True ⦄ := by
  unfold req_trace.decide.scan_prose
  step*

attribute [step] scan_prose_no_panic

/-- `req_trace::decide::check_ears_statement` はどのバイト列・EARS 型でも panic せず、
`ears = none` のときは `opening_mismatch = false`、句点数が 1 でないときは `not_one_sentence = true` を返す。 -/
@[step]
theorem check_ears_statement_spec (bytes : Slice Std.U8) (ears : Option EarsType) :
    req_trace.decide.check_ears_statement bytes ears ⦃ r =>
      (ears = none → r.opening_mismatch = false) ∧
      (r.full_stops ≠ 1#usize → r.not_one_sentence = true) ⦄ := by
  unfold req_trace.decide.check_ears_statement
  step*

end fraktory_tool_decision.ReqTrace
