//! A finding of a Trivy report.

use super::Section;
use crate::workflow::equal;

const FAIL: &[u8] = b"FAIL";

/// A finding of a Trivy report: where it comes from, whether its `.Status` is `FAIL`, and the number that the command
/// gave its rule ID. Equal IDs have equal numbers.
#[derive(Clone, Copy)]
pub struct Finding {
  /// The part of the result that the finding comes from.
  pub section: Section,
  /// Whether `.Status` is exactly `FAIL`.
  pub status_fail: bool,
  /// The number of the rule ID.
  pub id: u32,
}

impl Finding {
  /// A finding whose `.Status` is `status`. A status that is not a string is passed as the empty string.
  #[must_use]
  pub const fn new(section: Section, status: &[u8], id: u32) -> Self {
    Self { section, status_fail: equal(status, FAIL), id }
  }

  /// Whether the finding counts: every vulnerability and secret, and a misconfiguration whose `.Status` is `FAIL`
  /// (the `select(.Status == "FAIL")` of the former jq).
  #[must_use]
  pub const fn counted(self) -> bool {
    match self.section {
      | Section::Vulnerability | Section::Secret => true,
      | Section::Misconfiguration => self.status_fail,
    }
  }
}
