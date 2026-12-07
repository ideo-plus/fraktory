//! Why a `GH_REPO` value names no repository.

/// Why a non-empty `GH_REPO` value names no repository that the merge step can query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryMalformation {
  /// The value is not two or three segments separated by `/`.
  SegmentCount,
  /// A segment is empty: the value starts or ends with `/`, or holds `//`.
  EmptySegment,
  /// A segment is `.` or `..`, or holds a byte other than ASCII letters, digits, `-`, `_` and `.`.
  InvalidSegment,
  /// The host is neither `github.com` nor a subdomain of it, so `gh pr view` and `gh api` could reach different
  /// hosts.
  UnsupportedHost,
}
