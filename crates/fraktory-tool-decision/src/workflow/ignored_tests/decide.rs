//! Pure decision rules for auditing `#[ignore]` test attributes and allowlist staleness.

use super::{AuditVerdict, EntryInput, EntryVerdict, IssueState};

/// Decides whether a single `#[ignore]` occurrence is permitted.
///
/// Rules:
/// - (a) Without a non-empty reason (`!has_reason`), unconditionally rejected.
/// - (b) With an issue reference (`has_issue_ref`), permitted only when `issue_state` is [`IssueState::Open`]
///   (`Closed` and `Unknown` are rejected; Fail Closed).
/// - (c) Without an issue reference, permitted only when `(path, test_name, reason)` is registered in
///   `docs/ignored-tests-allowlist.tsv` (`allowlisted`).
#[must_use]
pub const fn decide_entry(input: EntryInput) -> EntryVerdict {
  if !input.has_reason {
    return EntryVerdict::RejectMissingReason;
  }
  if input.has_issue_ref {
    return match input.issue_state {
      | IssueState::Open => EntryVerdict::AllowOpenIssue,
      | IssueState::Closed => EntryVerdict::RejectClosedIssue,
      | IssueState::Unknown => EntryVerdict::RejectUnknownIssue,
    };
  }
  if input.allowlisted {
    EntryVerdict::AllowAllowlisted
  } else {
    EntryVerdict::RejectUnlistedReason
  }
}

/// Decides the overall audit verdict from the count of rejected entries, stale allowlist entries, and API status.
///
/// Passes only when `!api_failed && rejected_entries == 0 && stale_allowlist == 0`.
#[must_use]
pub const fn decide_audit(rejected_entries: u64, stale_allowlist: u64, api_failed: bool) -> AuditVerdict {
  if api_failed {
    return AuditVerdict::FailApiError;
  }
  if rejected_entries > 0 && stale_allowlist > 0 {
    return AuditVerdict::FailRejectedAndStale;
  }
  if rejected_entries > 0 {
    return AuditVerdict::FailRejectedEntries;
  }
  if stale_allowlist > 0 {
    return AuditVerdict::FailStaleAllowlist;
  }
  AuditVerdict::Pass
}
