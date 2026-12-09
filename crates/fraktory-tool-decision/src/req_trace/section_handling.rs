//! Specification section handling classification (required, excluded, or pending).

use super::bytes::equal;

// 要求
const HANDLING_REQUIRED: &[u8] = &[0xE8, 0xA6, 0x81, 0xE6, 0xB1, 0x82];
// 対象外
const HANDLING_EXCLUDED: &[u8] = &[0xE5, 0xAF, 0xBE, 0xE8, 0xB1, 0xA1, 0xE5, 0xA4, 0x96];
// 未着手
const HANDLING_PENDING: &[u8] = &[0xE6, 0x9C, 0xAA, 0xE7, 0x9D, 0x80, 0xE6, 0x89, 0x8B];

/// How the requirements document handles a section of a pinned specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionHandling {
  /// At least one requirement must cite this section.
  Required,
  /// Excluded from normative requirements with a written reason.
  Excluded,
  /// Normative section not yet written; always reported as a defect.
  Pending,
}

impl SectionHandling {
  /// Parses a Japanese section handling label from UTF-8 bytes.
  #[must_use]
  pub const fn parse_bytes(bytes: &[u8]) -> Option<Self> {
    if equal(bytes, HANDLING_REQUIRED) {
      Some(Self::Required)
    } else if equal(bytes, HANDLING_EXCLUDED) {
      Some(Self::Excluded)
    } else if equal(bytes, HANDLING_PENDING) {
      Some(Self::Pending)
    } else {
      None
    }
  }

  /// Whether this handling requires a non-empty reason column in the sections TSV.
  #[must_use]
  pub const fn requires_reason(self) -> bool {
    !matches!(self, Self::Required)
  }
}
