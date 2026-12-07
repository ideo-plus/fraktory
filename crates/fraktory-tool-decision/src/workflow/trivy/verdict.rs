//! The verdict on a Trivy report.

/// The verdict on a Trivy report.
#[derive(Clone, Copy)]
pub enum Verdict {
  /// The report is missing or empty. The step fails without a summary.
  MissingReport,
  /// No finding counts. The summary says so, and the step passes.
  Clean,
  /// Some finding counts. The summary lists the rule IDs and their counts, and the step fails.
  Found,
}

impl Verdict {
  /// Whether the step passes.
  #[must_use]
  pub const fn passes(self) -> bool {
    matches!(self, Self::Clean)
  }
}
