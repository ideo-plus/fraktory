//! Branch existence observation for a candidate merge group run.

/// Whether the head branch of a candidate workflow run is live, confirmed gone, or unreadable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchStatus {
  /// The branch exists in the ref listing or on re-check.
  Live,
  /// The branch was absent from the listing and confirmed absent on re-check.
  Gone,
  /// Branch existence could not be determined due to an API error.
  Unknown,
}
