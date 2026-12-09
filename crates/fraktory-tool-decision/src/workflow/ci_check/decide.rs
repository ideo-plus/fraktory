//! Pure decision functions for CI check hardening.

use super::{
  CiJob, ConcurrencyDecision, ConcurrencyGroupKind, DispatchJobFilter, PushMainQueueState, SynCheckBasePlan,
  SynCheckGuardVerdict,
};
use crate::{gate::line_end, mutate_model::changes::names_commit, workflow::equal};

const SUPPRESSION_MARKER: &[u8] = b"syn-check:";

/// Decides the concurrency group and `cancel-in-progress` flag for `.github/workflows/main-pr-ci.yml`.
///
/// - `merge_group` runs always take `MainPrCiMergeGroup` (isolated by `head_sha` and `run_attempt`) and are never
///   cancelled.
/// - First-attempt `pull_request` runs share `MainPrCiPullRequest` per PR number.
/// - Re-runs (`run_attempt != 1`) and other events take `MainPrCiIsolatedRun`.
/// - `cancel-in-progress` is `true` strictly when `event == "pull_request" && action == "synchronize"`.
#[must_use]
pub const fn decide_main_pr_ci_concurrency(event: &[u8], action: &[u8], run_attempt: u32) -> ConcurrencyDecision {
  let is_pr = equal(event, b"pull_request");
  let cancel = is_pr && equal(action, b"synchronize");
  let group = if equal(event, b"merge_group") {
    ConcurrencyGroupKind::MainPrCiMergeGroup
  } else if is_pr && run_attempt == 1 {
    ConcurrencyGroupKind::MainPrCiPullRequest
  } else {
    ConcurrencyGroupKind::MainPrCiIsolatedRun
  };
  ConcurrencyDecision::new(group, cancel)
}

/// Decides the concurrency group and `cancel-in-progress` flag for `.github/workflows/ci.yml`.
///
/// - Calls from other workflows (`!workflow_is_ci`, such as `workflow_call` from `main-pr-ci.yml` or
///   `lean-cache-keepalive.yml`) always take `CiIsolatedRun` with `cancel_in_progress = false`.
/// - First-attempt `push` to `refs/heads/main` takes `CiPushMain` with `cancel_in_progress = false` (GitHub Actions
///   1-running + 1-pending serialization).
/// - First-attempt `pull_request` takes `CiPullRequest` and cancels only when `action == "synchronize"`.
/// - Re-runs (`run_attempt != 1`), `workflow_dispatch`, and other events take `CiIsolatedRun`.
#[must_use]
pub const fn decide_ci_concurrency(
  workflow_is_ci: bool,
  event: &[u8],
  ref_is_main: bool,
  action: &[u8],
  run_attempt: u32,
) -> ConcurrencyDecision {
  if !workflow_is_ci {
    return ConcurrencyDecision::new(ConcurrencyGroupKind::CiIsolatedRun, false);
  }
  let is_pr = equal(event, b"pull_request");
  let cancel = is_pr && equal(action, b"synchronize");
  let group = if equal(event, b"push") && ref_is_main && run_attempt == 1 {
    ConcurrencyGroupKind::CiPushMain
  } else if is_pr && run_attempt == 1 {
    ConcurrencyGroupKind::CiPullRequest
  } else {
    ConcurrencyGroupKind::CiIsolatedRun
  };
  ConcurrencyDecision::new(group, cancel)
}

/// Models GitHub Actions 1-running + 1-pending enqueue semantics for `ci-push-main` (`cancel-in-progress: false`).
///
/// - When idle, the new run starts immediately as `running`.
/// - When one run is running and none is pending, the new run waits as `pending`.
/// - When one run is running and one is pending, the running run is never cancelled; the newest run replaces the
///   pending run and increments `replaced_count`.
#[must_use]
pub const fn enqueue_push_main(state: PushMainQueueState, run_id: u32) -> PushMainQueueState {
  match state.running {
    | None => PushMainQueueState::new(Some(run_id), None, state.replaced_count),
    | Some(running) => match state.pending {
      | None => PushMainQueueState::new(Some(running), Some(run_id), state.replaced_count),
      | Some(_) => {
        let next_replaced = if state.replaced_count < u32::MAX { state.replaced_count + 1 } else { u32::MAX };
        PushMainQueueState::new(Some(running), Some(run_id), next_replaced)
      },
    },
  }
}

/// Models completion of the currently running `ci-push-main` workflow, promoting the pending run if present.
#[must_use]
pub const fn finish_push_main(state: PushMainQueueState) -> PushMainQueueState {
  PushMainQueueState::new(state.pending, None, state.replaced_count)
}

/// Decides whether `job` in `.github/workflows/ci.yml` runs for the given workflow/event/input combination.
///
/// Matches the `if:` conditions on `check`, `quint`, `veil`, `aislop`, `lean`, and `qnt-mutants` in
/// `.github/workflows/ci.yml`:
/// - `inputs.lean-only` skips every job except `Lean`.
/// - `merge_group` skips `QntMutants`.
/// - Direct `workflow_dispatch` on `CI` (`workflow_is_ci && event == "workflow_dispatch"`) filters by `dispatch_filter`.
/// - `workflow_call` callers (`!workflow_is_ci`, e.g. `Main PR CI` and `Lean Cache Keepalive`) are unaffected by
///   `dispatch_filter`.
#[must_use]
pub const fn should_run_ci_job(
  job: CiJob,
  workflow_is_ci: bool,
  event: &[u8],
  lean_only: bool,
  dispatch_filter: DispatchJobFilter,
) -> bool {
  if lean_only && !matches!(job, CiJob::Lean) {
    return false;
  }
  if matches!(job, CiJob::QntMutants) && equal(event, b"merge_group") {
    return false;
  }
  if workflow_is_ci && equal(event, b"workflow_dispatch") {
    return match (dispatch_filter, job) {
      | (DispatchJobFilter::All, _)
      | (DispatchJobFilter::Check, CiJob::Check)
      | (DispatchJobFilter::Quint, CiJob::Quint)
      | (DispatchJobFilter::Veil, CiJob::Veil)
      | (DispatchJobFilter::Aislop, CiJob::Aislop)
      | (DispatchJobFilter::Lean, CiJob::Lean)
      | (DispatchJobFilter::QntMutants, CiJob::QntMutants) => true,
      | _ => false,
    };
  }
  true
}

/// Resolves how `syn-check-guard` compares against a base commit across all 4 CI events.
///
/// - `pull_request` and `merge_group` require a non-empty, non-zero base SHA (fail closed with `MissingBase`).
/// - `push` compares against `push_before` when it names a commit, and skips on an empty or all-zero `before`.
/// - `workflow_dispatch` compares against `dispatch_base` when provided, and otherwise skips.
#[must_use]
pub const fn decide_syn_check_base(
  event: &[u8],
  pr_base: &[u8],
  merge_group_base: &[u8],
  push_before: &[u8],
  dispatch_base: &[u8],
) -> SynCheckBasePlan {
  if equal(event, b"pull_request") {
    if names_commit(pr_base) {
      SynCheckBasePlan::ComparePullRequest
    } else {
      SynCheckBasePlan::MissingBase
    }
  } else if equal(event, b"merge_group") {
    if names_commit(merge_group_base) {
      SynCheckBasePlan::CompareMergeGroup
    } else {
      SynCheckBasePlan::MissingBase
    }
  } else if equal(event, b"push") {
    if names_commit(push_before) {
      SynCheckBasePlan::ComparePushBefore
    } else {
      SynCheckBasePlan::SkipBaseDiff
    }
  } else if equal(event, b"workflow_dispatch") {
    if names_commit(dispatch_base) {
      SynCheckBasePlan::CompareDispatchBase
    } else {
      SynCheckBasePlan::SkipBaseDiff
    }
  } else {
    SynCheckBasePlan::SkipBaseDiff
  }
}

/// Computes the final verdict of `cargo xtask syn-check-guard`.
#[must_use]
pub const fn decide_syn_check_guard(
  has_suppression: bool,
  base_plan: SynCheckBasePlan,
  base_commit_exists: bool,
  base_script_exists: bool,
  base_violations: u32,
  head_violations: u32,
) -> SynCheckGuardVerdict {
  if has_suppression {
    return SynCheckGuardVerdict::SuppressionForbidden;
  }
  if head_violations > 0 {
    return SynCheckGuardVerdict::HeadViolations;
  }
  match base_plan {
    | SynCheckBasePlan::MissingBase => SynCheckGuardVerdict::MissingBase,
    | SynCheckBasePlan::SkipBaseDiff => SynCheckGuardVerdict::PassSkippedBase,
    | SynCheckBasePlan::ComparePullRequest
    | SynCheckBasePlan::CompareMergeGroup
    | SynCheckBasePlan::ComparePushBefore
    | SynCheckBasePlan::CompareDispatchBase => {
      if !base_commit_exists {
        SynCheckGuardVerdict::MissingBaseCommit
      } else if !base_script_exists {
        SynCheckGuardVerdict::MissingBaseScript
      } else if base_violations > 0 {
        SynCheckGuardVerdict::BaseRuleViolations
      } else {
        SynCheckGuardVerdict::Pass
      }
    },
  }
}

/// Whether `content` contains a forbidden `syn-check:` suppression comment.
///
/// Matches (ASCII case-insensitively):
/// - Any line comment opener (`//`, `///`, `//!`) or block comment opener (`/*`, `/**`, `/*!`) followed by optional
///   spaces/tabs and `syn-check:`.
/// - Any line starting with optional spaces/tabs, an optional `*` and spaces/tabs, and `syn-check:` (catching
///   continuation lines inside multi-line block comments).
#[must_use]
pub const fn has_syn_check_suppression(content: &[u8]) -> bool {
  has_suppression_with_marker(content, SUPPRESSION_MARKER)
}

const fn has_suppression_with_marker(content: &[u8], marker: &[u8]) -> bool {
  let mut start = 0;
  while start < content.len() {
    let end = line_end(content, start);
    if line_has_suppression(content, start, end, marker) {
      return true;
    }
    if end >= content.len() {
      return false;
    }
    start = end + 1;
  }
  false
}

/// Returns non-negative elapsed seconds between `started_at` and `finished_at`.
#[must_use]
#[allow(clippy::implicit_saturating_sub)]
pub const fn elapsed_seconds(started_at: u64, finished_at: u64) -> u64 {
  if finished_at >= started_at {
    finished_at - started_at
  } else {
    0
  }
}

/// Whether `elapsed_secs` strictly exceeds 80% of `timeout_minutes` (`timeout_minutes * 48` seconds).
///
/// Returns `false` when `timeout_minutes == 0` or on overflow.
#[must_use]
pub const fn exceeds_time_margin(elapsed_secs: u64, timeout_minutes: u64) -> bool {
  if timeout_minutes == 0 || timeout_minutes > u64::MAX / 48 {
    return false;
  }
  elapsed_secs > timeout_minutes * 48
}

const fn is_space_or_tab(byte: u8) -> bool {
  byte == b' ' || byte == b'\t'
}

const fn ascii_lower(byte: u8) -> u8 {
  if byte >= b'A' && byte <= b'Z' {
    byte + 32
  } else {
    byte
  }
}

const fn skip_spaces(bytes: &[u8], start: usize, end: usize) -> usize {
  let mut i = start;
  while i < end && i < bytes.len() && is_space_or_tab(bytes[i]) {
    i += 1;
  }
  i
}

const fn starts_with_marker_ci(bytes: &[u8], start: usize, end: usize, marker: &[u8]) -> bool {
  if start > end || end > bytes.len() || end - start < marker.len() {
    return false;
  }
  let mut i = 0;
  while i < marker.len() {
    if ascii_lower(bytes[start + i]) != marker[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn skip_stars(bytes: &[u8], start: usize, end: usize) -> usize {
  let mut i = start;
  while i < end && i < bytes.len() && bytes[i] == b'*' {
    i += 1;
  }
  i
}

const fn skip_comment_prefix(bytes: &[u8], start: usize, end: usize, is_line: bool) -> usize {
  let mut i = start;
  while i < end && i < bytes.len() {
    let next = bytes[i];
    if (is_line && (next == b'/' || next == b'!')) || (!is_line && (next == b'*' || next == b'!')) {
      i += 1;
    } else {
      return i;
    }
  }
  i
}

const fn next_string_state(state: u8, byte: u8) -> u8 {
  if state == 2 {
    1
  } else if state == 1 {
    if byte == b'\\' {
      2
    } else if byte == b'"' {
      0
    } else {
      1
    }
  } else if byte == b'"' {
    1
  } else {
    0
  }
}

const fn line_has_suppression(bytes: &[u8], start: usize, end: usize, marker: &[u8]) -> bool {
  // Check continuation-line form: `^[ \t]*(\*+[ \t]*)?syn-check:`
  let spaces_end = skip_spaces(bytes, start, end);
  let stars_end = skip_stars(bytes, spaces_end, end);
  let pos = if stars_end > spaces_end { skip_spaces(bytes, stars_end, end) } else { spaces_end };
  if starts_with_marker_ci(bytes, pos, end, marker) {
    return true;
  }
  // Scan outside string literals for `//[/!]*[ \t]*syn-check:` or `/*[*!]*[ \t]*syn-check:`
  let mut i = start;
  let mut str_state: u8 = 0;
  while i < end && i < bytes.len() {
    let byte = bytes[i];
    if str_state == 0
      && i + 1 < end
      && i + 1 < bytes.len()
      && byte == b'/'
      && (bytes[i + 1] == b'/' || bytes[i + 1] == b'*')
    {
      let is_line = bytes[i + 1] == b'/';
      let after = skip_comment_prefix(bytes, i + 2, end, is_line);
      let marker_pos = skip_spaces(bytes, after, end);
      if starts_with_marker_ci(bytes, marker_pos, end, marker) {
        return true;
      }
      if is_line {
        return false;
      }
    }
    str_state = next_string_state(str_state, byte);
    i += 1;
  }
  false
}
