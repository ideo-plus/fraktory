//! Where comments and reviews are read from.

/// Where comments and reviews made after the re-evaluation run are read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivitySource {
  /// Top-level comments (`issues/<n>/comments`).
  IssueComments,
  /// Review comments (`pulls/<n>/comments`).
  ReviewComments,
  /// Reviews.
  Reviews,
}
