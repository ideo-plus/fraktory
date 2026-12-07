//! A segment of a `GH_REPO` value.

/// The bytes `start..end` of a `GH_REPO` value that hold one of its `/`-separated segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
  /// The index of the first byte of the segment.
  pub start: usize,
  /// The index just past the last byte of the segment.
  pub end: usize,
}
