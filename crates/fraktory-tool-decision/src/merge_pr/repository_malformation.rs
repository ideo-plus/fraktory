//! Why a `GH_REPO` value names no repository.

/// Why a non-empty `GH_REPO` value is not `OWNER/REPO` or `HOST/OWNER/REPO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryMalformation {
  /// The value is not two or three segments separated by `/`.
  SegmentCount,
  /// A segment is empty: the value starts or ends with `/`, or holds `//`.
  EmptySegment,
  /// A segment is `.` or `..`, or holds a byte other than ASCII letters, digits, `-`, `_` and `.` (and `:` in the
  /// host, for a port).
  InvalidSegment,
}
