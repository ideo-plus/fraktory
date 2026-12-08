//! Parsed byte ranges of a valid Lean exemption declaration line.

use super::ExemptionKind;

/// Parsed fields of a syntactically valid Lean exemption declaration line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExemptionRecord {
  /// Strict 4-category exemption kind.
  pub kind: ExemptionKind,
  /// Byte range `(start, end)` of the file path in `<file:line>` (excluding `:line`).
  pub path_start: usize,
  /// Exclusive end byte offset of the file path in `<file:line>`.
  pub path_end: usize,
  /// Byte range `(start, end)` of the alternative verification path.
  pub alt_start: usize,
  /// Exclusive end byte offset of the alternative verification path.
  pub alt_end: usize,
}
