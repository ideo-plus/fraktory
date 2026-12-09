//! Pure decision functions for resolved-thread fix-commit verification and merge-group status aggregation.

use crate::{local_gate::evidence::SinceVerdict, workflow::succeeded};

use super::{CheckVerdict, MergeGroupStatusVerdict, ReplyInput, ReplyVerdict};

// Aeneas が非 ASCII 文字列リテラルを OCaml 10 進エスケープで出力し Lean 4 で構文エラーになるのを避けるため、UTF-8 バイト列で持つ。
// 対応済み
const FIX_WORD_1: &[u8] = &[0xE5, 0xAF, 0xBE, 0xE5, 0xBF, 0x9C, 0xE6, 0xB8, 0x88, 0xE3, 0x81, 0xBF];
// 対応しました
const FIX_WORD_2: &[u8] =
  &[0xE5, 0xAF, 0xBE, 0xE5, 0xBF, 0x9C, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0xBE, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0x9F];
// 対処しました
const FIX_WORD_3: &[u8] =
  &[0xE5, 0xAF, 0xBE, 0xE5, 0x87, 0xA6, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0xBE, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0x9F];
// 修正済み
const FIX_WORD_4: &[u8] = &[0xE4, 0xBF, 0xAE, 0xE6, 0xAD, 0xA3, 0xE6, 0xB8, 0x88, 0xE3, 0x81, 0xBF];
// 修正しました
const FIX_WORD_5: &[u8] =
  &[0xE4, 0xBF, 0xAE, 0xE6, 0xAD, 0xA3, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0xBE, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0x9F];
// 直しました
const FIX_WORD_6: &[u8] = &[0xE7, 0x9B, 0xB4, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0xBE, 0xE3, 0x81, 0x97, 0xE3, 0x81, 0x9F];

/// Aggregates `merge-group-pr`, `merge-group-review`, and `fix-commits` job results into the
/// `Check unresolved comments` commit status verdict (Fail Closed).
#[must_use]
pub const fn decide_merge_group_status(
  pr_result: &[u8],
  review_result: &[u8],
  fix_commits_result: &[u8],
) -> MergeGroupStatusVerdict {
  if !succeeded(pr_result) {
    return MergeGroupStatusVerdict::FailPrResolve;
  }
  if !succeeded(review_result) {
    return MergeGroupStatusVerdict::FailReview;
  }
  if !succeeded(fix_commits_result) {
    return MergeGroupStatusVerdict::FailFixCommits;
  }
  MergeGroupStatusVerdict::Success
}

/// Whether a non-bot follow-up reply cleanly rescues earlier claiming replies in the same thread:
/// it cites at least one pushed SHA and zero existing unpushed repository commits.
#[must_use]
pub const fn is_clean_followup_rescue(is_bot: bool, pushed_count: u64, existing_unpushed_count: u64) -> bool {
  !is_bot && pushed_count > 0 && existing_unpushed_count == 0
}

/// Whether a reply has at least one effective unpushed citation after classification:
/// any existing unpushed repository commit fails, and nonexistent hex tokens fail when no valid pushed SHA is cited.
#[must_use]
pub const fn has_effective_unpushed(pushed_count: u64, existing_unpushed_count: u64, nonexistent_count: u64) -> bool {
  existing_unpushed_count > 0 || (pushed_count == 0 && nonexistent_count > 0)
}

/// Evaluates one review-thread reply against the fix-commit policy.
#[must_use]
pub const fn decide_reply(input: ReplyInput) -> ReplyVerdict {
  if !input.is_resolved || input.is_bot || !input.claims_fix {
    return ReplyVerdict::Skip;
  }
  if input.rescued_by_followup {
    return ReplyVerdict::Pass;
  }
  if has_effective_unpushed(input.pushed_count, input.existing_unpushed_count, input.nonexistent_count) {
    return ReplyVerdict::FailUnpushedCommit;
  }
  if input.pushed_count > 0 {
    return ReplyVerdict::Pass;
  }
  match input.since_verdict {
    | SinceVerdict::Grandfathered => ReplyVerdict::Pass,
    | SinceVerdict::Enforce => ReplyVerdict::FailMissingSha,
    | SinceVerdict::InvalidTimestamp => ReplyVerdict::FailInvalidTimestamp,
  }
}

/// Aggregates API health, unread-reply thread count, and reply violation count into a check verdict (Fail Closed).
#[must_use]
pub const fn decide_check(api_failed: bool, unread_threads: u64, violation_count: u64) -> CheckVerdict {
  if api_failed {
    return CheckVerdict::FailApiError;
  }
  if unread_threads > 0 {
    return CheckVerdict::FailUnreadReplies;
  }
  if violation_count > 0 {
    return CheckVerdict::FailViolations;
  }
  CheckVerdict::Pass
}

const fn skip_leading_ws(body: &[u8]) -> usize {
  let mut i = 0;
  while i < body.len() {
    let b = body[i];
    if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
      i += 1;
    } else if body.len() - i >= 3 && b == 0xE3 && body[i + 1] == 0x80 && body[i + 2] == 0x80 {
      i += 3;
    } else {
      break;
    }
  }
  i
}

const fn starts_with_at(body: &[u8], offset: usize, prefix: &[u8]) -> bool {
  if offset > body.len() || body.len() - offset < prefix.len() {
    return false;
  }
  let mut i = 0;
  while i < prefix.len() {
    if body[offset + i] != prefix[i] {
      return false;
    }
    i += 1;
  }
  true
}

/// Whether `body` begins (after optional whitespace) with a Japanese fix-claim word.
#[must_use]
pub const fn starts_with_fix_word(body: &[u8]) -> bool {
  let start = skip_leading_ws(body);
  starts_with_at(body, start, FIX_WORD_1)
    || starts_with_at(body, start, FIX_WORD_2)
    || starts_with_at(body, start, FIX_WORD_3)
    || starts_with_at(body, start, FIX_WORD_4)
    || starts_with_at(body, start, FIX_WORD_5)
    || starts_with_at(body, start, FIX_WORD_6)
}
