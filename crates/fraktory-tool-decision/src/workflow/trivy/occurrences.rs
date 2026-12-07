//! The number of findings of one rule ID.

use super::Finding;

/// The number of findings in `findings` that count and have the rule ID `id`.
#[must_use]
pub const fn occurrences(findings: &[Finding], id: u32) -> usize {
  let mut count = 0;
  let mut index = 0;
  while index < findings.len() {
    let finding = findings[index];
    if finding.counted() && finding.id == id {
      count += 1;
    }
    index += 1;
  }
  count
}
