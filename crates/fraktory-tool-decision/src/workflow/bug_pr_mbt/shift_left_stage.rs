//! Valid shift-left stages for bug PR root-cause classification.

use crate::workflow::equal;

const STAGE_DESIGN: &[u8] = b"\xE8\xA8\xAD\xE8\xA8\x88";
const STAGE_SPEC: &[u8] = b"Spec";
const STAGE_QUINT: &[u8] = b"Quint";
const STAGE_STATIC: &[u8] = b"\xE9\x9D\x99\xE7\x9A\x84\xE6\xA4\x9C\xE6\x9F\xBB";
const STAGE_TEST: &[u8] = b"\xE8\xA9\xA6\xE9\xA8\x93\xE3\x81\xAE\xE5\xBC\xB7\xE3\x81\x95";
const STAGE_REVIEW: &[u8] = b"\xE3\x83\xAC\xE3\x83\x93\xE3\x83\xA5\xE3\x83\xBC";
const STAGE_CI_OPS: &[u8] = b"CI\xE3\x83\xBB\xE9\x81\x8B\xE7\x94\xA8";

/// Earliest stage that could have caught a bug before merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftLeftStage {
  /// Architecture or design stage.
  Design,
  /// Formal or prose specification stage (`Spec`).
  Spec,
  /// Quint model checking or MBT stage (`Quint`).
  Quint,
  /// Static analysis, types, or lints stage.
  StaticAnalysis,
  /// Test coverage or property-based test strength stage.
  TestStrength,
  /// Code review stage.
  Review,
  /// CI or operational checks stage.
  CiOps,
}

impl ShiftLeftStage {
  /// Parses a trimmed UTF-8 stage label into a [`ShiftLeftStage`].
  #[must_use]
  pub const fn parse(bytes: &[u8]) -> Option<Self> {
    if equal(bytes, STAGE_DESIGN) {
      Some(Self::Design)
    } else if equal(bytes, STAGE_SPEC) {
      Some(Self::Spec)
    } else if equal(bytes, STAGE_QUINT) {
      Some(Self::Quint)
    } else if equal(bytes, STAGE_STATIC) {
      Some(Self::StaticAnalysis)
    } else if equal(bytes, STAGE_TEST) {
      Some(Self::TestStrength)
    } else if equal(bytes, STAGE_REVIEW) {
      Some(Self::Review)
    } else if equal(bytes, STAGE_CI_OPS) {
      Some(Self::CiOps)
    } else {
      None
    }
  }
}
