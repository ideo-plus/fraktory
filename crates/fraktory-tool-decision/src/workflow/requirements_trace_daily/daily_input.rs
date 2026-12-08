//! Input for deciding the daily requirements traceability issue management action.

/// Inputs evaluated by [`super::decide`] for `requirements-trace-daily`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyInput {
  /// Whether `mise run trace-requirements` succeeded.
  pub trace_ok: bool,
  /// Whether `mise run check-attractor-spec-sections` succeeded.
  pub spec_sections_ok: bool,
  /// Whether at least one open issue carries the managed-issue marker.
  pub has_matching_open_issue: bool,
  /// Whether querying GitHub issues failed (Fail Closed).
  pub api_failed: bool,
}

impl DailyInput {
  /// Constructs a [`DailyInput`] from its four decision fields.
  #[must_use]
  pub const fn new(trace_ok: bool, spec_sections_ok: bool, has_matching_open_issue: bool, api_failed: bool) -> Self {
    Self { trace_ok, spec_sections_ok, has_matching_open_issue, api_failed }
  }
}
