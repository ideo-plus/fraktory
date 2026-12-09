//! Verdict for checking one section row in a specification section list.

/// Outcome of checking whether a specification section is properly covered or resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionCoverageVerdict {
  /// The section satisfies its handling rule.
  Ok,
  /// A `Required` section is not cited by any requirement in the paired file.
  UncitedRequired,
  /// A `Pending` section remains unwritten.
  Pending,
}

impl SectionCoverageVerdict {
  /// Whether this verdict reports a defect.
  #[must_use]
  pub const fn is_defect(self) -> bool {
    !matches!(self, Self::Ok)
  }
}
