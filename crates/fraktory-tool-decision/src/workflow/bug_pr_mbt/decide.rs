//! Pure decision functions for bug PR triage, shift-left validation, and overall outcome aggregation.

use super::{BugPrOutcome, EventKind, ShiftLeftInput, ShiftLeftVerdict, TriageDecision, TriageInput};
use crate::local_gate::evidence::SinceVerdict;

/// Decides whether a pull request or merge group requires full bug PR judgment.
///
/// Rules:
/// - `api_failed` always returns [`TriageDecision::FailApiError`] (Fail Closed).
/// - [`EventKind::Other`] returns [`TriageDecision::SkipUnsupportedEvent`] cleanly.
/// - [`EventKind::PullRequest`] and [`EventKind::WorkflowDispatch`] skip immediately when not targeting the default
///   branch.
/// - [`SinceVerdict::InvalidTimestamp`] returns [`TriageDecision::FailInvalidTimestamp`] (Fail Closed).
/// - [`SinceVerdict::Grandfathered`] returns [`TriageDecision::SkipGrandfathered`].
/// - If `closed_bug_issue_count > 0`, `has_bug_label`, or `has_mbt_or_shift_left_declaration`, returns
///   [`TriageDecision::Judge`]; otherwise returns [`TriageDecision::SkipNonBug`].
#[must_use]
pub const fn decide_triage(input: TriageInput) -> TriageDecision {
  if input.api_failed {
    return TriageDecision::FailApiError;
  }
  match input.event {
    | EventKind::Other => TriageDecision::SkipUnsupportedEvent,
    | EventKind::PullRequest | EventKind::WorkflowDispatch => {
      if !input.targets_default_branch {
        return TriageDecision::SkipNonBug;
      }
      match input.since_verdict {
        | SinceVerdict::InvalidTimestamp => TriageDecision::FailInvalidTimestamp,
        | SinceVerdict::Grandfathered => TriageDecision::SkipGrandfathered,
        | SinceVerdict::Enforce => {
          if input.closed_bug_issue_count > 0 || input.has_bug_label || input.has_mbt_or_shift_left_declaration {
            TriageDecision::Judge
          } else {
            TriageDecision::SkipNonBug
          }
        },
      }
    },
    | EventKind::MergeGroup => match input.since_verdict {
      | SinceVerdict::InvalidTimestamp => TriageDecision::FailInvalidTimestamp,
      | SinceVerdict::Grandfathered => TriageDecision::SkipGrandfathered,
      | SinceVerdict::Enforce => {
        if input.closed_bug_issue_count > 0 || input.has_bug_label || input.has_mbt_or_shift_left_declaration {
          TriageDecision::Judge
        } else {
          TriageDecision::SkipNonBug
        }
      },
    },
  }
}

/// Decides the shift-left verdict for one closed bug issue.
#[must_use]
pub const fn decide_shift_left(input: ShiftLeftInput) -> ShiftLeftVerdict {
  if !input.has_heading {
    return ShiftLeftVerdict::FailMissingHeading;
  }
  if input.stage_count == 0 {
    return ShiftLeftVerdict::FailMissingStage;
  }
  if input.stage_count > 1 {
    return ShiftLeftVerdict::FailDuplicateStage;
  }
  if !input.stage_valid {
    return ShiftLeftVerdict::FailInvalidStage;
  }
  if input.has_check_entry && input.has_reason_entry {
    return ShiftLeftVerdict::FailConflictingCheckAndReason;
  }
  if input.has_reason_entry {
    if input.reason_valid {
      ShiftLeftVerdict::PassWithReason
    } else {
      ShiftLeftVerdict::FailInvalidReason
    }
  } else if input.has_check_entry {
    if input.check_has_evidence {
      ShiftLeftVerdict::PassWithCheck
    } else {
      ShiftLeftVerdict::FailInvalidCheckEvidence
    }
  } else {
    ShiftLeftVerdict::FailMissingCheckAndReason
  }
}

/// Aggregates triage result and per-issue shift-left failure count into the overall [`BugPrOutcome`].
#[must_use]
pub const fn decide_bug_pr(triage: TriageDecision, failed_issue_count: u32) -> BugPrOutcome {
  match triage {
    | TriageDecision::FailApiError => BugPrOutcome::FailApiError,
    | TriageDecision::FailInvalidTimestamp => BugPrOutcome::FailInvalidTimestamp,
    | TriageDecision::SkipNonBug | TriageDecision::SkipGrandfathered | TriageDecision::SkipUnsupportedEvent => {
      BugPrOutcome::Skip
    },
    | TriageDecision::Judge => {
      if failed_issue_count == 0 {
        BugPrOutcome::Pass
      } else {
        BugPrOutcome::FailShiftLeft
      }
    },
  }
}
