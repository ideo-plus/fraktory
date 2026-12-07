//! Whether the step fails.

use super::{Finding, Verdict};

/// Whether any finding counts.
#[must_use]
pub const fn any_counted(findings: &[Finding]) -> bool {
  let mut index = 0;
  while index < findings.len() {
    if findings[index].counted() {
      return true;
    }
    index += 1;
  }
  false
}

/// The verdict on a report. `nonempty` is whether the report file exists and is not empty (`[[ -s "$REPORT" ]]`);
/// `findings` are the findings of the report.
#[must_use]
pub const fn decide(nonempty: bool, findings: &[Finding]) -> Verdict {
  if !nonempty {
    Verdict::MissingReport
  } else if any_counted(findings) {
    Verdict::Found
  } else {
    Verdict::Clean
  }
}
