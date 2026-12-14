#!/usr/bin/env bash
# Rust の crate（fraktory-domain と fraktory-tool-decision）を Charon と Aeneas で Lean に変換し、verification/lean の証明を検査する。
# mise の verify-lean タスクと lean-build タスクから呼ぶ。道具の版は mise.toml で固定している。
#
#   verify-lean.sh                     生成し直してから証明を検査する（手元で使う）
#   verify-lean.sh generate            Lean のファイルを生成し直す
#   verify-lean.sh check-generated     生成し直し、コミット済みのファイルと違えば失敗する
#   verify-lean.sh build [--no-cache]  コミット済みの生成ファイルと証明を検査する
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
lean_dir="$repo_root/verification/lean"
generated_dir="$lean_dir/FraktoryVerification/Generated"
charon_target_dir="$repo_root/target/charon"
# 証明の対象の関数と、そこから辿れるものだけを変換する。crate 全体の生成物は Lean でビルドできない
# （Iterator::find と NonZeroU64 が Aeneas のライブラリで解決できない）。理由と経緯は docs/lean-verification.md。
domain_start_from=(
  "fraktory_domain::attractor::max_retries::MaxRetries::total_attempts"
  "fraktory_domain::attractor::timeout::Timeout::parse_millis_bytes"
  "fraktory_domain::attractor::timeout::TimeUnit::parse_bytes"
  "fraktory_domain::attractor::timeout::TimeUnit::millis"
  "fraktory_domain::attractor::timeout::TimeUnit::millis_of"
  "fraktory_domain::attractor::timeout::TimeUnit::largest_dividing"
  "{impl core::cmp::Ord for fraktory_domain::attractor::edge_weight::EdgeWeight}"
  "fraktory_domain::attractor::node_id::check_identifier"
  "fraktory_domain::attractor::node_id::NodeId::parse"
  "fraktory_domain::attractor::shape::Shape::handler_type"
  "fraktory_domain::attractor::fidelity_mode::FidelityMode::parse_bytes"
  "fraktory_domain::attractor::fidelity_mode::FidelityMode::as_bytes"
  "fraktory_domain::attractor::reasoning_effort::ReasoningEffort::parse_bytes"
  "fraktory_domain::attractor::reasoning_effort::ReasoningEffort::as_bytes"
  "fraktory_domain::attractor::stage_status::StageStatus::parse_bytes"
  "fraktory_domain::attractor::stage_status::StageStatus::as_bytes"
  "fraktory_domain::attractor::built_in_handler_type::BuiltInHandlerType::parse_bytes"
  "fraktory_domain::attractor::built_in_handler_type::BuiltInHandlerType::as_bytes"
  "fraktory_domain::attractor::custom_handler_type::CustomHandlerType::check_bytes"
  "fraktory_domain::attractor::decimal::leading_digit_count"
  "fraktory_domain::attractor::decimal::decimal_value"
  "fraktory_domain::attractor::handler_type::HandlerType::classify_bytes"
  "fraktory_domain::attractor::handler_type::HandlerType::resolve_bytes"
)
# ツールの判断のライブラリ。入出力を持たないので、判断の関数をそのまま変換する。組み方は docs/tooling.md。
tool_decision_start_from=(
  "fraktory_tool_decision::merge_pr::decide::decide"
  "fraktory_tool_decision::merge_pr::check_state::CheckState::of"
  "fraktory_tool_decision::merge_pr::reason::Reason::outcome"
  "fraktory_tool_decision::merge_pr::run_wait::RunWait::after"
  "fraktory_tool_decision::merge_pr::repository_source::RepositorySource::of"
  "fraktory_tool_decision::gate::decide::decide"
  "fraktory_tool_decision::gate::reason::Reason::outcome"
  "fraktory_tool_decision::gate::gate_kind::GateKind::target_rule"
  "fraktory_tool_decision::gate::target_rule::TargetRule::any"
  "fraktory_tool_decision::gate::translate_dir::TranslateDir::readable"
  "fraktory_tool_decision::gate::stderr_plan::StderrPlan::new"
  "fraktory_tool_decision::gate::stderr_plan::StderrPlan::written"
  "fraktory_tool_decision::gate::failure_points::failure_points_at_change"
  "fraktory_tool_decision::gate::base_choice::BaseChoice::of"
  "fraktory_tool_decision::mutate_model::judge::judge"
  "fraktory_tool_decision::mutate_model::verdict::Verdict::rejected"
  "fraktory_tool_decision::mutate_model::expectation::Expectation::other_item"
  "fraktory_tool_decision::mutate_model::occurrence::Occurrence::of"
  "fraktory_tool_decision::mutate_model::mismatch_at::MismatchAt::read"
  "fraktory_tool_decision::mutate_model::changes::decide::decide"
  "fraktory_tool_decision::mutate_model::changes::reason::Reason::runs"
  "fraktory_tool_decision::mutate_model::changes::relevant::any_relevant"
  "fraktory_tool_decision::workflow::trigger::decide::decide"
  "fraktory_tool_decision::workflow::trigger::subscribed::subscribed"
  "fraktory_tool_decision::workflow::checkout::test_merge"
  "fraktory_tool_decision::workflow::checkout::merge_group_head"
  "fraktory_tool_decision::workflow::checkout::merge_group_first_parent"
  "fraktory_tool_decision::workflow::checkout::pull_request_base"
  "fraktory_tool_decision::workflow::ci_check::concurrency_decision::ConcurrencyDecision::new"
  "fraktory_tool_decision::workflow::ci_check::dispatch_job_filter::DispatchJobFilter::parse"
  "fraktory_tool_decision::workflow::ci_check::push_main_queue_state::PushMainQueueState::new"
  "fraktory_tool_decision::workflow::ci_check::syn_check_base_plan::SynCheckBasePlan::requires_base_comparison"
  "fraktory_tool_decision::workflow::ci_check::syn_check_base_plan::SynCheckBasePlan::is_error"
  "fraktory_tool_decision::workflow::ci_check::syn_check_guard_verdict::SynCheckGuardVerdict::passes"
  "fraktory_tool_decision::workflow::ci_check::decide::decide_main_pr_ci_concurrency"
  "fraktory_tool_decision::workflow::ci_check::decide::decide_ci_concurrency"
  "fraktory_tool_decision::workflow::ci_check::decide::enqueue_push_main"
  "fraktory_tool_decision::workflow::ci_check::decide::finish_push_main"
  "fraktory_tool_decision::workflow::ci_check::decide::should_run_ci_job"
  "fraktory_tool_decision::workflow::ci_check::decide::decide_syn_check_base"
  "fraktory_tool_decision::workflow::ci_check::decide::decide_syn_check_guard"
  "fraktory_tool_decision::workflow::ci_check::decide::has_syn_check_suppression"
  "fraktory_tool_decision::workflow::ci_check::decide::elapsed_seconds"
  "fraktory_tool_decision::workflow::ci_check::decide::exceeds_time_margin"
  "fraktory_tool_decision::workflow::lean_changes::base_source::BaseSource::of"
  "fraktory_tool_decision::workflow::lean_changes::decide::decide"
  "fraktory_tool_decision::workflow::lean_changes::reason::Reason::runs"
  "fraktory_tool_decision::workflow::lean_changes::relevant::any_relevant"
  "fraktory_tool_decision::workflow::veil_changes::base_source::VeilBaseSource::of"
  "fraktory_tool_decision::workflow::veil_changes::decide::decide"
  "fraktory_tool_decision::workflow::veil_changes::relevant::any_relevant"
  "fraktory_tool_decision::workflow::required::all_succeeded"
  "fraktory_tool_decision::workflow::queue_ref::queue_pr_number"
  "fraktory_tool_decision::workflow::sweep::decide::decide"
  "fraktory_tool_decision::workflow::sweep::decision::Decision::cancels"
  "fraktory_tool_decision::workflow::ignored_tests::issue_state::IssueState::combine"
  "fraktory_tool_decision::workflow::ignored_tests::entry_input::EntryInput::new"
  "fraktory_tool_decision::workflow::ignored_tests::entry_verdict::EntryVerdict::allows"
  "fraktory_tool_decision::workflow::ignored_tests::audit_verdict::AuditVerdict::passes"
  "fraktory_tool_decision::workflow::ignored_tests::decide::decide_entry"
  "fraktory_tool_decision::workflow::ignored_tests::decide::decide_audit"
  "fraktory_tool_decision::workflow::requirements_trace_daily::daily_input::DailyInput::new"
  "fraktory_tool_decision::workflow::requirements_trace_daily::issue_action::IssueAction::mutates_issue"
  "fraktory_tool_decision::workflow::requirements_trace_daily::issue_action::IssueAction::exits_cleanly"
  "fraktory_tool_decision::workflow::requirements_trace_daily::decide::is_managed_issue"
  "fraktory_tool_decision::workflow::requirements_trace_daily::decide::decide"
  "fraktory_tool_decision::workflow::bug_pr_mbt::event_kind::EventKind::parse"
  "fraktory_tool_decision::workflow::bug_pr_mbt::triage_input::TriageInput::new"
  "fraktory_tool_decision::workflow::bug_pr_mbt::triage_decision::TriageDecision::should_judge"
  "fraktory_tool_decision::workflow::bug_pr_mbt::triage_decision::TriageDecision::exits_cleanly"
  "fraktory_tool_decision::workflow::bug_pr_mbt::shift_left_stage::ShiftLeftStage::parse"
  "fraktory_tool_decision::workflow::bug_pr_mbt::shift_left_input::ShiftLeftInput::new"
  "fraktory_tool_decision::workflow::bug_pr_mbt::shift_left_verdict::ShiftLeftVerdict::passes"
  "fraktory_tool_decision::workflow::bug_pr_mbt::bug_pr_outcome::BugPrOutcome::exit_code"
  "fraktory_tool_decision::workflow::bug_pr_mbt::decide::decide_triage"
  "fraktory_tool_decision::workflow::bug_pr_mbt::decide::decide_shift_left"
  "fraktory_tool_decision::workflow::bug_pr_mbt::decide::decide_bug_pr"
  "fraktory_tool_decision::workflow::bug_pr_mbt::issue_ref_match::IssueRefMatch::new"
  "fraktory_tool_decision::workflow::bug_pr_mbt::issue_ref::next_closing_issue_ref"
  "fraktory_tool_decision::workflow::thread_fix_commits::merge_group_status_verdict::MergeGroupStatusVerdict::is_success"
  "fraktory_tool_decision::workflow::thread_fix_commits::reply_input::ReplyInput::new"
  "fraktory_tool_decision::workflow::thread_fix_commits::reply_verdict::ReplyVerdict::allows"
  "fraktory_tool_decision::workflow::thread_fix_commits::check_verdict::CheckVerdict::passes"
  "fraktory_tool_decision::workflow::thread_fix_commits::check_verdict::CheckVerdict::exit_code"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::decide_merge_group_status"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::is_clean_followup_rescue"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::has_effective_unpushed"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::decide_reply"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::decide_check"
  "fraktory_tool_decision::workflow::thread_fix_commits::decide::starts_with_fix_word"
  "fraktory_tool_decision::workflow::trivy::finding::Finding::new"
  "fraktory_tool_decision::workflow::trivy::occurrences::occurrences"
  "fraktory_tool_decision::workflow::trivy::decide::decide"
  "fraktory_tool_decision::workflow::trivy::verdict::Verdict::passes"
  "fraktory_tool_decision::workflow::weekly::decide::decide"
  "fraktory_tool_decision::workflow::weekly::reason::Reason::runs"
  "fraktory_tool_decision::workflow::weekly::failed::failed"
  "fraktory_tool_decision::workflow::weekly::durations::Durations::of"
  "fraktory_tool_decision::workflow::weekly::log::checker_ms"
  "fraktory_tool_decision::workflow::weekly::log::explored_states"
  "fraktory_tool_decision::workflow::weekly::log::explore_ms"
  "fraktory_tool_decision::workflow::weekly::log::starts_checker"
  "fraktory_tool_decision::local_gate::plan::decide::decide"
  "fraktory_tool_decision::local_gate::plan::decide::is_prod_rust"
  "fraktory_tool_decision::local_gate::plan::decide::is_quint_relevant"
  "fraktory_tool_decision::local_gate::plan::decide::is_lean_relevant"
  "fraktory_tool_decision::local_gate::plan::decide::is_veil_relevant"
  "fraktory_tool_decision::local_gate::plan::flags::Plan::needs_formal_tools"
  "fraktory_tool_decision::local_gate::mode::decide::decide"
  "fraktory_tool_decision::local_gate::mode::parallelism::decide_apalache_jobs"
  "fraktory_tool_decision::local_gate::evidence::decide::decide"
  "fraktory_tool_decision::local_gate::evidence::parse::parse_exemption_line"
  "fraktory_tool_decision::local_gate::evidence::reserved::has_reserved_val_invariant"
  "fraktory_tool_decision::local_gate::evidence::since::check_since"
  "fraktory_tool_decision::local_gate::lean_audit::classify::classify_axiom"
  "fraktory_tool_decision::local_gate::lean_audit::classify::is_axiom_allowed"
  "fraktory_tool_decision::local_gate::lean_audit::decide::decide"
  "fraktory_tool_decision::req_trace::artifact_kind::ArtifactKind::parse_bytes"
  "fraktory_tool_decision::req_trace::artifact_kind::ArtifactKind::is_syntax_valid"
  "fraktory_tool_decision::req_trace::artifact_kind::ArtifactKind::admits_path"
  "fraktory_tool_decision::req_trace::requirement_status::RequirementStatus::is_draft_value"
  "fraktory_tool_decision::req_trace::requirement_id_span::RequirementIdSpan::parse"
  "fraktory_tool_decision::req_trace::tag_span::TagSpan::parse"
  "fraktory_tool_decision::req_trace::ears_type::EarsType::parse_bytes"
  "fraktory_tool_decision::req_trace::ears_report::EarsReport::is_valid"
  "fraktory_tool_decision::req_trace::section_handling::SectionHandling::parse_bytes"
  "fraktory_tool_decision::req_trace::section_handling::SectionHandling::requires_reason"
  "fraktory_tool_decision::req_trace::section_coverage_verdict::SectionCoverageVerdict::is_defect"
  "fraktory_tool_decision::req_trace::tag_site_input::TagSiteInput::new"
  "fraktory_tool_decision::req_trace::tag_site_verdict::TagSiteVerdict::is_valid"
  "fraktory_tool_decision::req_trace::tag_target_input::TagTargetInput::new"
  "fraktory_tool_decision::req_trace::tag_target_verdict::TagTargetVerdict::covers"
  "fraktory_tool_decision::req_trace::requirement_coverage_verdict::RequirementCoverageVerdict::is_defect"
  "fraktory_tool_decision::req_trace::test_attributes_input::TestAttributesInput::new"
  "fraktory_tool_decision::req_trace::decide::decide_tag_site"
  "fraktory_tool_decision::req_trace::decide::decide_tag_target"
  "fraktory_tool_decision::req_trace::decide::decide_requirement_coverage"
  "fraktory_tool_decision::req_trace::decide::decide_section_coverage"
  "fraktory_tool_decision::req_trace::decide::decide_section_row_reason_ok"
  "fraktory_tool_decision::req_trace::decide::is_running_test"
  "fraktory_tool_decision::req_trace::decide::is_valid_section_id"
  "fraktory_tool_decision::req_trace::decide::opens_as_ears"
  "fraktory_tool_decision::req_trace::decide::check_ears_statement"
  "fraktory_tool_decision::quint_lean::translation_mode::TranslationMode::is_action"
  "fraktory_tool_decision::quint_lean::qualifier_kind::QualifierKind::parse_bytes"
  "fraktory_tool_decision::quint_lean::mode_verdict::ModeVerdict::is_accepted"
  "fraktory_tool_decision::quint_lean::let_binding_verdict::LetBindingVerdict::is_supported"
  "fraktory_tool_decision::quint_lean::state_arg_verdict::StateArgVerdict::is_allowed"
  "fraktory_tool_decision::quint_lean::action_call_verdict::ActionCallVerdict::is_allowed"
  "fraktory_tool_decision::quint_lean::tuple_support_verdict::TupleSupportVerdict::is_supported"
  "fraktory_tool_decision::quint_lean::record_match_verdict::RecordMatchVerdict::is_unique"
  "fraktory_tool_decision::quint_lean::itf_invariant_verdict::ItfInvariantVerdict::emits_check"
  "fraktory_tool_decision::quint_lean::opcode_category::OpcodeCategory::is_supported"
  "fraktory_tool_decision::quint_lean::opcode_category::OpcodeCategory::classify_bytes"
  "fraktory_tool_decision::quint_lean::decide::decide_definition_mode"
  "fraktory_tool_decision::quint_lean::decide::is_invariant_definition"
  "fraktory_tool_decision::quint_lean::decide::decide_let_binding"
  "fraktory_tool_decision::quint_lean::decide::decide_var_access"
  "fraktory_tool_decision::quint_lean::decide::decide_state_arg"
  "fraktory_tool_decision::quint_lean::decide::decide_action_call"
  "fraktory_tool_decision::quint_lean::decide::decide_tuple_arity"
  "fraktory_tool_decision::quint_lean::decide::is_valid_tuple_item_index"
  "fraktory_tool_decision::quint_lean::decide::decide_record_match"
  "fraktory_tool_decision::quint_lean::decide::decide_itf_invariant"
  "fraktory_tool_decision::quint_lean::decide::is_plain_ascii_ident"
  "fraktory_tool_decision::quint_lean::decide::is_lean_keyword"
  "fraktory_tool_decision::quint_lean::decide::needs_lean_quoting"
  "fraktory_tool_decision::quint_lean::decide::is_generated_name"
  "fraktory_tool_decision::quint_lean::decide::is_atomic_term"
)

require_tool() {
  if ! command -v "$1" >/dev/null 2>&1; then
    printf 'verify-lean.sh: 必須ツール %s が見つかりません（Fail Closed）。\n' "$1" >&2
    exit 2
  fi
}

check_lean_version() {
  require_tool lean
  local expected actual
  expected=$(<"$lean_dir/lean-toolchain")
  actual="leanprover/lean4:v$(lean --version | sed -n 's/^Lean (version \([^,]*\),.*/\1/p')"
  if [[ "$expected" != "$actual" ]]; then
    printf 'Lean の版が違います: verification/lean/lean-toolchain=%s 実行環境=%s\n' "$expected" "$actual" >&2
    exit 1
  fi
}

check_aeneas_pins() {
  require_tool aeneas
  require_tool charon
  local expected aeneas_root aeneas_lean aeneas_commit lake_rev
  expected=$(<"$lean_dir/lean-toolchain")
  aeneas_root=$(dirname "$(readlink -f "$(command -v aeneas)")")
  aeneas_lean=$(<"$aeneas_root/backends/lean/lean-toolchain")
  if [[ "$expected" != "$aeneas_lean" ]]; then
    printf 'Lean の版が違います: verification/lean/lean-toolchain=%s Aeneas=%s\n' "$expected" "$aeneas_lean" >&2
    exit 1
  fi
  aeneas_commit=$(aeneas -version | sed -n 's/^aeneas nightly-[0-9.]*-\([0-9a-f]*\)$/\1/p')
  lake_rev=$(sed -n 's/^rev = "\([0-9a-f]*\)"$/\1/p' "$lean_dir/lakefile.toml")
  if [[ -z "$aeneas_commit" || "$lake_rev" != "$aeneas_commit"* ]]; then
    printf 'Aeneas のコミットが違います: mise.toml=%s verification/lean/lakefile.toml=%s\n' \
      "${aeneas_commit:-<不明>}" "${lake_rev:-<不明>}" >&2
    exit 1
  fi
}

generate() {
  check_aeneas_pins
  local rust_toolchain
  rust_toolchain=$(charon toolchain-version)
  rustup toolchain install "$rust_toolchain" --profile minimal \
    --component rustc-dev --component llvm-tools --component rust-src --component miri

  rm -rf "$generated_dir"
  mkdir -p "$charon_target_dir" "$generated_dir"
  translate crates/fraktory-domain fraktory_domain "${domain_start_from[@]}"
  translate crates/fraktory-tool-decision fraktory_tool_decision "${tool_decision_start_from[@]}"
}

# translate <crate のディレクトリ> <LLBC の名前> <変換の起点...>
# crate を Charon で LLBC にし、Aeneas で Lean にする。生成するファイルの名前は crate の名前から決まる。
translate() {
  local crate_dir=$repo_root/$1 llbc=$charon_target_dir/$2.llbc
  shift 2
  local start_from_args=() item
  for item in "$@"; do
    start_from_args+=(--start-from "$item")
  done
  (cd "$crate_dir" && CARGO_TARGET_DIR="$charon_target_dir" charon cargo --preset=aeneas "${start_from_args[@]}" --dest-file "$llbc")
  aeneas -backend lean -abort-on-error -dest "$generated_dir" "$llbc"
}

check_generated() {
  generate
  local untracked
  untracked=$(git -C "$repo_root" ls-files --others --exclude-standard -- "$generated_dir")
  if [[ -n "$untracked" ]] || ! git -C "$repo_root" --no-pager diff --exit-code -- "$generated_dir" >&2; then
    [[ -z "$untracked" ]] || printf 'コミットされていないファイル:\n%s\n' "$untracked" >&2
    echo 'コミット済みの Lean のファイルが Rust のコードと合っていません。mise run verify-lean を実行し、生成されたファイルをコミットしてください。' >&2
    exit 1
  fi
}

build() {
  local cache_mode=--try-cache
  if [[ "${1:-}" == --no-cache ]]; then
    cache_mode=--no-cache
  fi
  check_lean_version
  require_tool lake
  cd "$lean_dir"
  # Aeneas の lakefile は CI があると AeneasMeta を共有ライブラリにしない。リリースのビルド済みファイルは
  # CI なしで作られているので、CI があると trace が食い違い、Aeneas の Lean ライブラリを作り直してしまう。
  env -u CI lake exe cache get
  env -u CI lake build "$cache_mode" --wfail
}

find_heavy_queue() {
  if [[ -n "${FRAKTORY_HEAVY_QUEUE+x}" ]]; then
    [[ -n "$FRAKTORY_HEAVY_QUEUE" && -x "$FRAKTORY_HEAVY_QUEUE" ]] && printf '%s\n' "$FRAKTORY_HEAVY_QUEUE"
    return 0
  fi
  if [[ -n "${HOME:-}" && -x "$HOME/.local/bin/heavy-queue" ]]; then
    printf '%s\n' "$HOME/.local/bin/heavy-queue"
    return 0
  fi
  command -v heavy-queue 2>/dev/null || true
}

enter_lean_slot() {
  if [[ "${GITHUB_ACTIONS:-}" == "true" ]]; then
    return 0
  fi
  if [[ -n "${CI:-}" && "${CI:-}" != "false" && "${CI:-}" != "0" ]]; then
    printf 'verify-lean.sh: GITHUB_ACTIONS=true が未設定のまま CI=%s が指定されています。ローカルで CI 迂回はできません。\n' "$CI" >&2
    exit 2
  fi
  if [[ -n "${FRAKTORY_HEAVY_QUEUE+x}" && -z "${FRAKTORY_HEAVY_QUEUE}" ]]; then
    printf 'verify-lean.sh: FRAKTORY_HEAVY_QUEUE が空に設定されています。heavy-queue を迂回できません。\n' >&2
    exit 2
  fi
  if [[ -n "${FRAKTORY_LEAN_SLOT:-}" ]]; then
    if [[ -z "${HEAVY_QUEUE_HELD:-}" ]]; then
      printf 'verify-lean.sh: HEAVY_QUEUE_HELD が無い状態で FRAKTORY_LEAN_SLOT が設定されています。札の外で迂回はできません。\n' >&2
      exit 2
    fi
    return 0
  fi
  local hq
  hq=$(find_heavy_queue)
  if [[ -z "$hq" ]]; then
    printf 'verify-lean.sh: heavy-queue が見つかりません。ローカル実行では heavy-queue --kind lean が必須です。\n' >&2
    exit 2
  fi
  FRAKTORY_LEAN_SLOT=1 exec "$hq" run --kind lean -- "$0" "$@"
}

case "${1:-all}" in
  all|generate|check-generated|build)
    enter_lean_slot "$@"
    ;;
  *)
    printf '使い方: %s [all|generate|check-generated|build [--no-cache]]\n' "$0" >&2
    exit 2
    ;;
esac

case "${1:-all}" in
  all)
    generate
    build
    ;;
  generate) generate ;;
  check-generated) check_generated ;;
  build) build "${2:-}" ;;
esac
