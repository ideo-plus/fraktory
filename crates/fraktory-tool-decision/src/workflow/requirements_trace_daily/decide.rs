//! Pure decision rules for daily requirements traceability automatic issue management.

use super::{DailyInput, IssueAction};
use crate::gate::holds_at;

/// Unique HTML comment marker embedded in issues managed by `requirements-trace-daily`.
pub const MANAGED_ISSUE_MARKER: &[u8] = b"<!-- fraktory:requirements-trace-daily -->";

/// Whether `body` contains `pattern` at any byte offset.
///
/// Scans by index in a `while` loop over [`holds_at`] with `pattern` bound outside the loop so Aeneas translates it
/// cleanly without bodiless slice/iterator axioms or per-iteration const borrows.
#[must_use]
const fn contains_bytes(body: &[u8], pattern: &[u8]) -> bool {
  if pattern.is_empty() {
    return true;
  }
  if body.len() < pattern.len() {
    return false;
  }
  let limit = body.len() - pattern.len() + 1;
  let mut index = 0;
  while index < limit {
    if holds_at(body, index, pattern) {
      return true;
    }
    index += 1;
  }
  false
}

/// Whether `body` contains [`MANAGED_ISSUE_MARKER`] at any byte offset.
#[must_use]
pub const fn is_managed_issue(body: &[u8]) -> bool {
  contains_bytes(body, MANAGED_ISSUE_MARKER)
}

/// Decides which issue management action to execute for `requirements-trace-daily`.
///
/// Rules:
/// - If `api_failed`, returns [`IssueAction::FailApiError`] without mutating any issue (Fail Closed).
/// - If both `trace_ok` and `spec_sections_ok` are true:
///   - returns [`IssueAction::CloseIssue`] when `has_matching_open_issue` is true,
///   - returns [`IssueAction::NoOp`] otherwise (never opens, updates, or closes an issue when healthy).
/// - If at least one check failed:
///   - returns [`IssueAction::UpdateIssue`] when `has_matching_open_issue` is true (prevents duplicate issues),
///   - returns [`IssueAction::OpenIssue`] otherwise.
#[must_use]
pub const fn decide(input: DailyInput) -> IssueAction {
  if input.api_failed {
    return IssueAction::FailApiError;
  }
  if input.trace_ok && input.spec_sections_ok {
    if input.has_matching_open_issue {
      IssueAction::CloseIssue
    } else {
      IssueAction::NoOp
    }
  } else if input.has_matching_open_issue {
    IssueAction::UpdateIssue
  } else {
    IssueAction::OpenIssue
  }
}
